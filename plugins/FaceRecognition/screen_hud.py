import json
import os
import sys
import time
import subprocess
import shutil
import pickle
import numpy as np
from typing import List, Dict, Tuple, Optional
import atexit

class PluginState:
    """FaceRecognition插件状态管理类"""
    
    def __init__(self):
        self.ready = False
        self.venv_dir = None
        self.venv_site = None
        self.face_analyzer = None
        self.providers = []
        self.known_faces = {}
        self.known_face_names = []
        
        # Target tracking and temporal stability related variables
        self.target_tracks = {}  # Store tracking targets: {track_id: {bbox, angle, name, confidence, last_seen, lost_frames}}
        self.next_track_id = 1
        self.locked_target = None  # Locked target ID
        self.locked_target_name = None  # Locked target name
        self.last_frame_time = 0
        self.frame_interval = 0.033  # ~30fps
        self.min_retention_time = 0.3  # Minimum retention time 300ms
        self.max_lost_frames = 5  # Maximum lost frames
        self.ema_alpha = 0.7  # EMA smoothing coefficient
        self.iou_threshold = 0.3  # IoU matching threshold

# 全局插件状态实例
_plugin_state = PluginState()

def _calculate_iou(bbox1, bbox2):
    """Calculate IoU between two bounding boxes"""
    x1, y1, w1, h1 = bbox1
    x2, y2, w2, h2 = bbox2
    
    # Convert to top-left and bottom-right coordinates
    x1_1, y1_1, x1_2, y1_2 = x1, y1, x1 + w1, y1 + h1
    x2_1, y2_1, x2_2, y2_2 = x2, y2, x2 + w2, y2 + h2
    
    # Calculate intersection
    x_left = max(x1_1, x2_1)
    y_top = max(y1_1, y2_1)
    x_right = min(x1_2, x2_2)
    y_bottom = min(y1_2, y2_2)
    
    if x_right < x_left or y_bottom < y_top:
        return 0.0
    
    intersection = (x_right - x_left) * (y_bottom - y_top)
    
    # Calculate union
    area1 = w1 * h1
    area2 = w2 * h2
    union = area1 + area2 - intersection
    
    return intersection / union if union > 0 else 0.0

def _update_tracks(new_boxes, current_time):
    """Update tracking targets, implement target association and temporal stability"""
    state = _plugin_state
    
    # Clean up expired tracks
    expired_tracks = []
    for track_id, track in state.target_tracks.items():
        if current_time - track['last_seen'] > state.min_retention_time:
            expired_tracks.append(track_id)
    
    for track_id in expired_tracks:
        del state.target_tracks[track_id]
        if track_id == state.locked_target:
            state.locked_target = None
            state.locked_target_name = None
    
    # If no new faces detected, return stable results from previous frame
    if not new_boxes:
        stable_boxes = []
        for track_id, track in state.target_tracks.items():
            if track['lost_frames'] <= state.max_lost_frames:
                # Use stable results from previous frame
                stable_boxes.append([
                    track['bbox'][0], track['bbox'][1], 
                    track['bbox'][2], track['bbox'][3],
                    track['angle'], track['name'], track['confidence']
                ])
        return stable_boxes
    
    # Match newly detected faces with existing tracks
    matched_tracks = set()
    matched_boxes = set()
    
    # Prioritize matching locked target
    if state.locked_target and state.locked_target in state.target_tracks:
        locked_track = state.target_tracks[state.locked_target]
        for i, box in enumerate(new_boxes):
            if i in matched_boxes:
                continue
            x, y, w, h, angle, name, confidence = box
            iou = _calculate_iou([x, y, w, h], locked_track['bbox'])
            if iou > state.iou_threshold:
                # Update locked target
                _update_track(state.locked_target, box, current_time)
                matched_tracks.add(state.locked_target)
                matched_boxes.add(i)
                break
    
    # Match other targets
    for i, box in enumerate(new_boxes):
        if i in matched_boxes:
            continue
            
        x, y, w, h, angle, name, confidence = box
        best_match_id = None
        best_iou = 0.0
        
        for track_id, track in state.target_tracks.items():
            if track_id in matched_tracks:
                continue
            iou = _calculate_iou([x, y, w, h], track['bbox'])
            if iou > best_iou and iou > state.iou_threshold:
                best_iou = iou
                best_match_id = track_id
        
        if best_match_id:
            # Update existing track
            _update_track(best_match_id, box, current_time)
            matched_tracks.add(best_match_id)
            matched_boxes.add(i)
        else:
            # Create new track
            track_id = state.next_track_id
            state.next_track_id += 1
            state.target_tracks[track_id] = {
                'bbox': [x, y, w, h],
                'angle': angle,
                'name': name,
                'confidence': confidence,
                'last_seen': current_time,
                'lost_frames': 0
            }
            matched_tracks.add(track_id)
            matched_boxes.add(i)
    
    # Update unmatched tracks
    for track_id, track in state.target_tracks.items():
        if track_id not in matched_tracks:
            track['lost_frames'] += 1
    
    # Select output results: prioritize locked target, otherwise select best target
    output_boxes = []
    if state.locked_target and state.locked_target in state.target_tracks:
        track = state.target_tracks[state.locked_target]
        if track['lost_frames'] <= state.max_lost_frames:
            output_boxes.append([
                track['bbox'][0], track['bbox'][1],
                track['bbox'][2], track['bbox'][3],
                track['angle'], track['name'], track['confidence']
            ])
    else:
        # Select best target (sorted by confidence and size)
        available_tracks = []
        for track_id, track in state.target_tracks.items():
            if track['lost_frames'] <= state.max_lost_frames:
                area = track['bbox'][2] * track['bbox'][3]
                available_tracks.append((track_id, track, area, track['confidence']))
        
        if available_tracks:
            # Sort by confidence first, then by area
            available_tracks.sort(key=lambda x: (x[3], x[2]), reverse=True)
            best_track = available_tracks[0][1]
            output_boxes.append([
                best_track['bbox'][0], best_track['bbox'][1],
                best_track['bbox'][2], best_track['bbox'][3],
                best_track['angle'], best_track['name'], best_track['confidence']
            ])
            
            # Automatically lock best target
            state.locked_target = available_tracks[0][0]
            state.locked_target_name = best_track['name']
    
    return output_boxes

def _update_track(track_id, box, current_time):
    """Update tracking target using EMA"""
    state = _plugin_state
    
    x, y, w, h, angle, name, confidence = box
    track = state.target_tracks[track_id]
    
    # EMA smooth update bbox
    alpha = state.ema_alpha
    track['bbox'] = [
        int(alpha * x + (1 - alpha) * track['bbox'][0]),
        int(alpha * y + (1 - alpha) * track['bbox'][1]),
        int(alpha * w + (1 - alpha) * track['bbox'][2]),
        int(alpha * h + (1 - alpha) * track['bbox'][3])
    ]
    
    # EMA smooth update angle
    track['angle'] = alpha * angle + (1 - alpha) * track['angle']
    
    # Update other information
    track['name'] = name
    track['confidence'] = confidence
    track['last_seen'] = current_time
    track['lost_frames'] = 0


def _to_serializable(obj):
    """Convert structures containing numpy types to native types that can be JSON serialized.

    - numpy.generic (e.g. float32/int64) -> Python native scalar via .item()
    - numpy.ndarray -> Python list via .tolist()
    - list/tuple -> recursive conversion
    - dict -> recursive conversion
    Other types returned as-is
    """
    try:
        import numpy as _np  # Local import to avoid global pollution
        if isinstance(obj, _np.generic):
            return obj.item()
        if isinstance(obj, _np.ndarray):
            return obj.tolist()
    except Exception:
        # numpy may not be available yet, ignore and continue
        pass

    if isinstance(obj, list):
        return [_to_serializable(x) for x in obj]
    if isinstance(obj, tuple):
        return tuple(_to_serializable(x) for x in obj)
    if isinstance(obj, dict):
        return {k: _to_serializable(v) for k, v in obj.items()}
    return obj

def _plugin_dir():
    return os.path.dirname(os.path.abspath(__file__))


def _venv_paths():
    state = _plugin_state
    if state.venv_dir and state.venv_site:
        return state.venv_dir, state.venv_site
    base = _plugin_dir()
    venv_dir = os.path.join(base, ".venv")
    # Windows venv site-packages
    site = os.path.join(venv_dir, "Lib", "site-packages") if os.name == "nt" else os.path.join(venv_dir, "lib", f"python{sys.version_info.major}.{sys.version_info.minor}", "site-packages")
    state.venv_dir, state.venv_site = venv_dir, site
    return state.venv_dir, state.venv_site


def _ensure_venv():
    venv_dir, site = _venv_paths()
    if not os.path.isdir(venv_dir) or not os.path.isdir(site):
        # Create venv
        try:
            subprocess.run([sys.executable, "-m", "venv", venv_dir], check=True)
        except Exception:
            # Retry with ensurepip if needed
            subprocess.run([sys.executable, "-m", "venv", venv_dir, "--without-pip"], check=True)
            subprocess.run([os.path.join(venv_dir, "Scripts", "python.exe" if os.name == "nt" else "bin/python"), "-m", "ensurepip", "--upgrade"], check=True)
    # Put site-packages to sys.path in front
    if os.path.isdir(site) and site not in sys.path:
        sys.path.insert(0, site)
    return venv_dir, site


def _pip_exe(venv_dir):
    if os.name == "nt":
        return os.path.join(venv_dir, "Scripts", "pip.exe")
    return os.path.join(venv_dir, "bin", "pip")


def _python_exe(venv_dir):
    if os.name == "nt":
        return os.path.join(venv_dir, "Scripts", "python.exe")
    return os.path.join(venv_dir, "bin", "python")


def _install_deps(venv_dir):
    pip = _pip_exe(venv_dir)
    py = _python_exe(venv_dir)
    # Ensure pip itself is up-to-date
    try:
        subprocess.run([py, "-m", "pip", "install", "--upgrade", "pip", "setuptools", "wheel"], check=True)
    except Exception:
        pass
    
    # Install insightface and onnxruntime with GPU support
    pkgs = [
        "numpy>=1.24",
        "opencv-python-headless>=4.8",
        "insightface>=0.7.3",
        "onnxruntime-gpu>=1.16.0",  # GPU version first
        "Pillow>=10.0",
    ]
    
    try:
        print("[FaceRecognition] Installing GPU dependencies...")
        subprocess.run([pip, "install", "--disable-pip-version-check", "--no-input", "--upgrade", *pkgs], check=True)
        print("[FaceRecognition] GPU dependencies installed successfully")
    except Exception as e:
        print(f"[FaceRecognition] GPU installation failed, trying CPU version: {e}")
        # Fallback to CPU version
        pkgs_cpu = [
            "numpy>=1.24",
            "opencv-python-headless>=4.8",
            "insightface>=0.7.3",
            "onnxruntime>=1.16.0",  # CPU version
            "Pillow>=10.0",
        ]
        try:
            print("[FaceRecognition] Installing CPU dependencies...")
            subprocess.run([pip, "install", "--disable-pip-version-check", "--no-input", "--upgrade", *pkgs_cpu], check=True)
            print("[FaceRecognition] CPU dependencies installed successfully")
        except Exception as e2:
            print(f"[FaceRecognition] CPU installation also failed: {e2}")
            raise e2


def _setup_onnx_providers():
    """Setup ONNX Runtime execution providers with smart fallback strategy"""
    state = _plugin_state
    
    try:
        import onnxruntime as ort
        
        # Get available execution providers
        available_providers = ort.get_available_providers()
        print(f"[FaceRecognition] Available execution providers: {available_providers}")
        
        # Smart provider selection with fallback strategy
        if 'CUDAExecutionProvider' in available_providers:
            state.providers = ['CUDAExecutionProvider', 'CPUExecutionProvider']
            print("[FaceRecognition] Using CUDA acceleration")
        elif 'DmlExecutionProvider' in available_providers:
            # Try DirectML first, but be ready to fallback to CPU
            state.providers = ['DmlExecutionProvider', 'CPUExecutionProvider']
            print("[FaceRecognition] Using DirectML acceleration with CPU fallback")
        else:
            state.providers = ['CPUExecutionProvider']
            print("[FaceRecognition] Using CPU execution")
            
        return True
    except Exception as e:
        print(f"[FaceRecognition] Failed to setup ONNX providers: {e}")
        return False


def _ensure_imports_and_models():
    """Ensure insightface import and model loading with smart fallback"""
    state = _plugin_state
    
    try:
        import insightface
        from insightface.app import FaceAnalysis
        
        # Setup ONNX providers
        if not _setup_onnx_providers():
            return False
        
        # Lazy load model
        if state.face_analyzer is None:
            print("[FaceRecognition] Loading insightface model...")
            
            # Try to load with current providers first
            try:
                state.face_analyzer = FaceAnalysis(
                    name='buffalo_l',  # Use same model as screen-ghost for compatibility
                    providers=state.providers
                )
                state.face_analyzer.prepare(ctx_id=0, det_size=(640, 640))  # Same size as screen-ghost
                print("[FaceRecognition] insightface model loaded successfully with primary providers")
                return True
            except Exception as e:
                print(f"[FaceRecognition] Primary provider failed: {e}")
                
                # Fallback strategy: try different providers
                fallback_providers = [
                    ['CPUExecutionProvider'],  # Always reliable fallback
                ]
                
                # If we had DirectML, try it alone first
                if 'DmlExecutionProvider' in state.providers:
                    fallback_providers.insert(0, ['DmlExecutionProvider'])
                
                for providers in fallback_providers:
                    try:
                        print(f"[FaceRecognition] Trying fallback providers: {providers}")
                        state.face_analyzer = FaceAnalysis(
                            name='buffalo_l',
                            providers=providers
                        )
                        state.face_analyzer.prepare(ctx_id=0, det_size=(640, 640))
                        print(f"[FaceRecognition] Model loaded successfully with fallback providers: {providers}")
                        return True
                    except Exception as fallback_e:
                        print(f"[FaceRecognition] Fallback providers {providers} failed: {fallback_e}")
                        continue
                
                # All attempts failed
                print("[FaceRecognition] All provider attempts failed")
                return False
        
        return True
        
    except Exception as e:
        print(f"[FaceRecognition] Failed to load insightface model: {e}")
        return False


def _load_known_faces():
    """Load known face features"""
    state = _plugin_state
    faces_dir = os.path.join(_plugin_dir(), "known_faces")
    if not os.path.exists(faces_dir):
        print(f"[FaceRecognition] Known_faces directory not found, creating: {faces_dir}")
        os.makedirs(faces_dir)
        return
    
    print(f"[FaceRecognition] Starting to load known face features...")
    
    # Load known face feature file
    features_file = os.path.join(faces_dir, "face_features.pkl")
    if os.path.exists(features_file):
        try:
            with open(features_file, 'rb') as f:
                data = pickle.load(f)
                state.known_faces = data.get('encodings', {})
                state.known_face_names = data.get('names', [])
            
            print(f"[FaceRecognition] Successfully loaded from feature file: {len(state.known_face_names)} known faces")
            for name in state.known_face_names:
                feature_count = len(state.known_faces.get(name, []))
                print(f"[FaceRecognition]   - {name}: {feature_count} features")
            
        except Exception as e:
            print(f"[FaceRecognition] Failed to load feature file: {e}")
            print("[FaceRecognition] Will regenerate feature file")
            state.known_faces = {}
            state.known_face_names = []
    
    # If no feature file or loading failed, generate from images
    if not state.known_faces:
        print("[FaceRecognition] Starting to generate face features from images...")
        _generate_face_features(faces_dir)
    else:
        print("[FaceRecognition] Using saved feature file, skipping regeneration")


def _generate_face_features(faces_dir):
    """Generate face features from images"""
    state = _plugin_state
    
    if state.face_analyzer is None:
        print("[FaceRecognition] Face analyzer not initialized, cannot generate features")
        return
    
    print(f"[FaceRecognition] Starting to generate face features from directory: {os.path.basename(faces_dir)}")
    
    total_person_dirs = 0
    successful_person_dirs = 0
    
    for person_name in os.listdir(faces_dir):
        person_dir = os.path.join(faces_dir, person_name)
        if not os.path.isdir(person_dir) or person_name == "__pycache__":
            continue
        
        total_person_dirs += 1
        print(f"[FaceRecognition] Processing person directory: {person_name}")
        
        encodings = []
        image_count = 0
        successful_images = 0
        
        for img_file in os.listdir(person_dir):
            if img_file.lower().endswith(('.jpg', '.jpeg', '.png')):
                image_count += 1
                img_path = os.path.join(person_dir, img_file)
                try:
                    # Use PIL to read images, avoid OpenCV Chinese path issues
                    from PIL import Image
                    import cv2
                    
                    # First read image with PIL
                    pil_img = Image.open(img_path)
                    # Convert to RGB
                    rgb_img = pil_img.convert('RGB')
                    # Convert to numpy array
                    img_array = np.array(rgb_img)
                    
                    # Detect faces and extract features
                    faces = state.face_analyzer.get(img_array)
                    if faces:
                        # Get first detected face
                        face = faces[0]
                        if hasattr(face, 'embedding') and face.embedding is not None:
                            encodings.append(face.embedding)
                            successful_images += 1
                        else:
                            print(f"[FaceRecognition] {img_file}: Face object has no embedding attribute")
                    else:
                        print(f"[FaceRecognition] {img_file}: No face detected")
                
                except Exception as e:
                    print(f"[FaceRecognition] {img_file}: Processing failed - {e}")
        
        if encodings:
            state.known_faces[person_name] = encodings
            state.known_face_names.append(person_name)
            successful_person_dirs += 1
            print(f"[FaceRecognition] {person_name}: Successfully extracted {len(encodings)}/{image_count} features")
        else:
            print(f"[FaceRecognition] {person_name}: No features successfully extracted ({image_count} images)")
    
    print(f"[FaceRecognition] Feature generation completed: {successful_person_dirs}/{total_person_dirs} directories successful")
    
    # Save features to file
    if state.known_faces:
        features_file = os.path.join(faces_dir, "face_features.pkl")
        try:
            with open(features_file, 'wb') as f:
                pickle.dump({
                    'encodings': state.known_faces,
                    'names': state.known_face_names
                }, f)
            print(f"[FaceRecognition] Saved {len(state.known_face_names)} known face features to file")
        except Exception as e:
            print(f"[FaceRecognition] Failed to save feature file: {e}")
    else:
        print("[FaceRecognition] Warning: No face features successfully generated")


def _detect_and_recognize_faces(image_dict, scale=1.0, min_face=48, max_face=1024):
    """Detect and recognize faces"""
    state = _plugin_state
    if state.face_analyzer is None:
        return []
    
    width = int(image_dict.get("width", 0))
    height = int(image_dict.get("height", 0))
    data = image_dict.get("data")
    
    if not isinstance(data, (bytes, bytearray)) or width <= 0 or height <= 0:
        return []
    
    arr = np.frombuffer(data, dtype=np.uint8)
    
    try:
        img = arr.reshape(height, width, 4)
    except Exception:
        return []
    
    # Convert to RGB
    import cv2
    rgb_img = cv2.cvtColor(img, cv2.COLOR_BGRA2RGB)
    
    # Scale processing
    s = float(scale) if scale and scale > 0 else 1.0
    if abs(s - 1.0) > 1e-6:
        new_w = max(1, int(round(width * s)))
        new_h = max(1, int(round(height * s)))
        working_img = cv2.resize(rgb_img, (new_w, new_h), interpolation=cv2.INTER_LINEAR)
        inv = 1.0 / s
    else:
        working_img = rgb_img
        new_w, new_h = width, height
        inv = 1.0
    
    # Use insightface to detect faces
    faces = state.face_analyzer.get(working_img)
    
    # If no faces detected, return empty result
    if not faces:
        return []
    
    boxes = []
    for face in faces:
        # Get bounding box
        bbox = face.bbox.astype(np.int32)
        x, y, w, h = bbox[0], bbox[1], bbox[2] - bbox[0], bbox[3] - bbox[1]
        
        # Filter too small or too large faces
        if w < min_face or h < min_face or w > max_face or h > max_face:
            continue
        
        # Scale to original size
        ox = int(round(x * inv))
        oy = int(round(y * inv))
        ow = int(round(w * inv))
        oh = int(round(h * inv))
        
        # Boundary clipping
        ox = max(0, min(ox, width - 1))
        oy = max(0, min(oy, height - 1))
        ow = max(1, min(ow, width - ox))
        oh = max(1, min(oh, height - oy))
        
        # Face recognition - only return recognized faces
        recognized_name = None
        confidence = 0.0
        
        if state.known_faces and hasattr(face, 'embedding') and face.embedding is not None:
            # Compare with known face features
            best_match = None
            best_distance = float('inf')
            
            for name, encodings in state.known_faces.items():
                for encoding in encodings:
                    if len(encoding) == len(face.embedding):
                        # Calculate cosine similarity distance
                        distance = 1 - np.dot(face.embedding, encoding) / (np.linalg.norm(face.embedding) * np.linalg.norm(encoding))
                        if distance < best_distance:
                            best_distance = distance
                            best_match = name
            
            # Set threshold, distance < 0.5 considered same person
            if best_match and best_distance < 0.5:
                recognized_name = best_match
                confidence = 1.0 - best_distance
                print(f"Face recognition success: {best_match}, distance: {best_distance:.4f}, confidence: {confidence:.4f}")
            else:
                print(f"Face recognition failed: best match {best_match}, distance: {best_distance:.4f} (threshold: 0.5)")
                # Skip unrecognized faces
                continue
        
        # If we reach here, we have a recognized face
        # Calculate face angle (using insightface kps keypoints)
        angle = 0.0
        if hasattr(face, 'kps') and face.kps is not None and len(face.kps) >= 5:
            try:
                # insightface kps format: [right_eye, left_eye, nose, right_mouth_corner, left_mouth_corner]
                eye_a = face.kps[0]
                eye_b = face.kps[1]

                # Sort by image x from small to large, ensure dx is positive, avoid near 180 degrees flip
                if eye_a[0] <= eye_b[0]:
                    left_eye, right_eye = eye_a, eye_b
                else:
                    left_eye, right_eye = eye_b, eye_a

                dx = float(right_eye[0] - left_eye[0])
                dy = float(right_eye[1] - left_eye[1])

                if abs(dx) > 0.5:  # Ensure sufficient horizontal difference
                    # Screen coordinate system y is downward, opposite to mathematical coordinates, so negate to get CCW as positive angle
                    raw = np.degrees(np.arctan2(dy, dx))
                    angle = -float(raw)

                    # Normalize to [-90, 90], avoid upside down (near +/-180 degrees)
                    if angle > 90.0:
                        angle -= 180.0
                    elif angle < -90.0:
                        angle += 180.0

                    if abs(angle) <= 1.0:
                        angle = 0.0
                    else:
                        print(f"Face angle detected: raw={raw:.2f} degrees, normalized={angle:.2f} degrees (dy={dy:.1f}, dx={dx:.1f})")
                else:
                    print(f"Eye x-coordinate difference too small: dx={dx:.1f}")

            except Exception as e:
                print(f"Angle calculation error: {e}")
                angle = 0.0
        
        # Return result: [x, y, w, h, angle, name, confidence]
        boxes.append([ox, oy, ow, oh, angle, recognized_name, float(confidence)])
    
    return boxes


def _simple_smooth_faces(faces, current_time):
    """Simple face smoothing for performance - replaces complex temporal stability"""
    state = _plugin_state
    
    if not faces:
        return []
    
    # Simple approach: just return the first detected face with basic smoothing
    if len(faces) > 0:
        face = faces[0]
        x, y, w, h, angle, name, confidence = face
        
        # Simple smoothing: if we have a previous face, smooth the position
        if state.target_tracks:
            # Use the first track for simple smoothing
            track_id = list(state.target_tracks.keys())[0]
            track = state.target_tracks[track_id]
            
            # Simple EMA smoothing
            alpha = 0.8  # Higher alpha for more responsive movement
            smoothed_x = int(alpha * x + (1 - alpha) * track.get('x', x))
            smoothed_y = int(alpha * y + (1 - alpha) * track.get('y', y))
            smoothed_w = int(alpha * w + (1 - alpha) * track.get('w', w))
            smoothed_h = int(alpha * h + (1 - alpha) * track.get('h', h))
            
            # Update track
            track.update({
                'x': smoothed_x, 'y': smoothed_y, 'w': smoothed_w, 'h': smoothed_h,
                'angle': angle, 'name': name, 'confidence': confidence,
                'last_seen': current_time
            })
            
            return [[smoothed_x, smoothed_y, smoothed_w, smoothed_h, angle, name, confidence]]
        else:
            # First detection, create a simple track
            track_id = state.next_track_id
            state.next_track_id += 1
            state.target_tracks[track_id] = {
                'x': x, 'y': y, 'w': w, 'h': h,
                'angle': angle, 'name': name, 'confidence': confidence,
                'last_seen': current_time
            }
            
            return [[x, y, w, h, angle, name, confidence]]
    
    return []


def _cleanup_resources():
    """Clean up plugin resources"""
    state = _plugin_state
    
    try:
        # Clean up insightface model
        if state.face_analyzer is not None:
            # Try to release model resources
            if hasattr(state.face_analyzer, 'release'):
                state.face_analyzer.release()
            state.face_analyzer = None
            print("[FaceRecognition] insightface model released")
        
        # Clean up feature data in memory
        state.known_faces.clear()
        state.known_face_names.clear()
        
        # Clean up ONNX providers
        state.providers.clear()
        
        print("[FaceRecognition] Resource cleanup completed")
        
    except Exception as e:
        print(f"[FaceRecognition] Error during resource cleanup: {e}")


def plugin_init() -> bool:
    """插件初始化函数
    
    Returns:
        bool: 初始化是否成功
    """
    state = _plugin_state
    try:
        print("[FaceRecognition] Starting plugin initialization...")
        venv_dir, _ = _ensure_venv()
        _install_deps(venv_dir)
        # Ensure venv site-packages is importable in current interpreter
        _, site = _venv_paths()
        if os.path.isdir(site) and site not in sys.path:
            sys.path.insert(0, site)
        _ensure_imports_and_models()
        _load_known_faces()
        state.ready = True
        print("[FaceRecognition] Plugin initialized successfully")
        
        # Register cleanup function on exit
        atexit.register(_cleanup_resources)
        
        return True
    except Exception as e:
        # Best-effort: try without venv but with system packages
        try:
            print("[FaceRecognition] Virtual environment init failed, trying system packages...")
            _ensure_imports_and_models()
            _load_known_faces()
            state.ready = True
            print("[FaceRecognition] Plugin initialized successfully (using system packages)")
            
            # Register cleanup function on exit
            atexit.register(_cleanup_resources)
            
            return True
        except Exception:
            state.ready = False
            print(f"[FaceRecognition] Plugin initialization failed: {e}")
            return False


def plugin_ready() -> bool:
    """检查插件是否准备就绪
    
    Returns:
        bool: 插件是否准备就绪
    """
    return _plugin_state.ready


def plugin_interval() -> int:
    """返回插件轮询间隔（毫秒）
    
    此接口由Rust后端读取以设置监控线程轮询间隔。
    如果此接口缺失或读取失败，后端将不会休眠。
    
    Returns:
        int: 轮询间隔（毫秒）
    """
    return 0  # FaceRecognition插件使用0ms轮询间隔


def plugin_process(image) -> str:
    """处理截图数据，检测和识别人脸
    
    Args:
        image: 来自Rust的截图数据字典，包含width, height, data(bytes)
    
    Returns:
        str: JSON字符串，包含检测到的人脸坐标、姓名和置信度信息
    """
    state = _plugin_state
    try:
        if not state.ready:
            return json.dumps([])
        
        _ensure_imports_and_models()
        
        # Get current time for tracking
        current_time = time.time()
        
        # Frame rate control: limit detection frequency to 10fps
        if current_time - state.last_frame_time < 0.1:  # 100ms interval
            # Return stable results from previous frame
            stable_boxes = _update_tracks([], current_time)
            return json.dumps(_to_serializable(stable_boxes))
        
        state.last_frame_time = current_time
        
        # Detect faces
        detect_start = time.time()
        raw_boxes = _detect_and_recognize_faces(
            image,
            scale=0.5,  # Same as screen-ghost for compatibility
            min_face=48,  # Same as screen-ghost
            max_face=1024,  # Same as screen-ghost
        )
        detect_time = (time.time() - detect_start) * 1000
        if detect_time > 100:  # Only log slow detections
            print(f"[FaceRecognition] Detection time: {detect_time:.1f}ms, detected {len(raw_boxes)} faces")
        
        # Apply target tracking and temporal stability
        stable_boxes = _update_tracks(raw_boxes, current_time)
        
        # Safely convert any numpy types before serialization
        return json.dumps(_to_serializable(stable_boxes))
        
    except Exception as e:
        print(f"[FaceRecognition] plugin_process error: {e}")
        # Return stable results from previous frame on exception, not empty array
        try:
            current_time = time.time()
            stable_boxes = _update_tracks([], current_time)
            return json.dumps(_to_serializable(stable_boxes))
        except:
            return json.dumps([])


def plugin_cleanup() -> bool:
    """插件清理函数
    
    Returns:
        bool: 清理是否成功
    """
    try:
        _cleanup_resources()
        print("[FaceRecognition] Plugin destruction completed")
        return True
    except Exception as e:
        print(f"[FaceRecognition] plugin_cleanup error: {e}")
        return False


def plugin_info() -> str:
    """返回插件信息
    
    Returns:
        str: JSON字符串，包含插件的基本信息
    """
    state = _plugin_state
    info = {
        "name": "FaceRecognition",
        "version": "1.0.0",
        "description": "人脸识别插件，基于insightface实现高精度人脸检测和识别",
        "author": "Screen HUD Team",
        "features": [
            "实时人脸检测",
            "已知人脸识别",
            "目标跟踪和稳定性",
            "GPU/CPU自适应加速",
            "虚拟环境管理"
        ],
        "status": {
            "ready": state.ready,
            "face_analyzer_loaded": state.face_analyzer is not None,
            "known_faces_count": len(state.known_face_names),
            "providers": state.providers,
            "tracking_targets": len(state.target_tracks)
        },
        "configuration": {
            "model": "buffalo_l",
            "detection_scale": 0.5,
            "min_face_size": 48,
            "max_face_size": 1024,
            "recognition_threshold": 0.5,
            "frame_rate_limit": "10fps",
            "tracking_enabled": True
        },
        "requirements": [
            "insightface>=0.7.3",
            "onnxruntime-gpu>=1.16.0",
            "opencv-python-headless>=4.8",
            "numpy>=1.24",
            "Pillow>=10.0"
        ],
        "tags": ["face-recognition", "computer-vision", "ai", "tracking", "gpu-accelerated"]
    }
    return json.dumps(info, ensure_ascii=False, indent=2)
