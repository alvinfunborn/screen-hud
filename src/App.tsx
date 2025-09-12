import { useState, useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import "./App.css";
import PythonInstallationProgress from "./components/PythonInstallationProgress";
import iconSvg from "./assets/icon.svg";

// 动态渲染插件信息的组件
function PluginInfoDisplay({ data }: { data: any }) {
  return (
    <div className="plugin-info">
      <pre className="plugin-info-json">
        {JSON.stringify(data, null, 2)}
      </pre>
    </div>
  );
}

// 统一封装 tauri invoke 调用，输出耗时与错误
async function invokeWithLog<T>(cmd: string, args?: any): Promise<T> {
	const t0 = performance.now();
	console.info(`[tauri] invoke -> ${cmd}`, args ?? {});
	try {
		const res = await invoke<T>(cmd as any, args);
		const ms = Math.round(performance.now() - t0);
		if (ms > 50) {
			console.info(`[tauri] invoke <- ${cmd} ok (${ms} ms)`);
		} else {
			console.debug(`[tauri] invoke <- ${cmd} ok (${ms} ms)`);
		}
		return res;
	} catch (e) {
		const ms = Math.round(performance.now() - t0);
		console.error(`[tauri] invoke <- ${cmd} failed (${ms} ms)`, e);
		throw e;
	}
}

type MonitorInfo = {
  id: number;
  x: number;
  y: number;
  width: number;
  height: number;
  scale_factor: number;
};

type Rect = {
  x: number;
  y: number;
  width: number;
  height: number;
};

type FaceAngleItem = Rect & {
  angle: number; // degrees, CCW positive
};

type ImagePayload = {
  width: number;
  height: number;
  data: number[]; // BGRA
};

// 后端直接 emit Vec<Rect>，前端按数组解析
// type FrameInfo = Record<string, Rect[]>;

function App() {
  const [monitors, setMonitors] = useState<MonitorInfo[]>([]);
  const [plugins, setPlugins] = useState<string[]>([]);
  const [activeHud, setActiveHud] = useState<string>("default");
  const [isMaximized, setIsMaximized] = useState<boolean>(false);
  // 记录每个显示器运行的插件：monitorId -> pluginName
  const [monitorPlugins, setMonitorPlugins] = useState<Record<number, string>>({});
  const [faceRects, setFaceRects] = useState<Rect[]>([]);
  const [faceAngles, setFaceAngles] = useState<FaceAngleItem[]>([]);
  const viewportRef = useRef<HTMLDivElement | null>(null);
  const [viewportSize, setViewportSize] = useState<{ width: number; height: number }>({ width: 800, height: 400 });
  const imageCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const [toast, setToast] = useState<string>("");
  
  // 新增：插件标签滚动相关状态
  const [canScrollLeft, setCanScrollLeft] = useState<boolean>(false);
  const [canScrollRight, setCanScrollRight] = useState<boolean>(false);
  const pluginTabsRef = useRef<HTMLDivElement | null>(null);
  
  // 新增：插件信息悬停相关状态
  const [pluginInfo, setPluginInfo] = useState<any>(null);
  const [hoveredPlugin, setHoveredPlugin] = useState<string | null>(null);
  const [tooltipPosition, setTooltipPosition] = useState<{ x: number; y: number }>({ x: 0, y: 0 });
  const [hideTimeout, setHideTimeout] = useState<NodeJS.Timeout | null>(null);

  // 计算当前运行中的显示器集合（用于兼容现有逻辑）
  const runningSet = new Set(Object.keys(monitorPlugins).map(Number));

  // 窗口控制
  const handleMinimize = async () => {
    try { await getCurrentWindow().minimize(); } catch (e) { console.error(e); }
  };
  const handleMaximize = async () => {
    try {
      const win = getCurrentWindow();
      const isMax = await win.isMaximized();
      if (isMax) {
        await win.unmaximize();
        setIsMaximized(false);
      } else {
        await win.maximize();
        setIsMaximized(true);
      }
    } catch (e) { console.error(e); }
  };
  const handleClose = async () => {
    try { await getCurrentWindow().close(); } catch (e) { console.error(e); }
  };

  const showToast = (msg: string) => {
    setToast(msg);
    window.setTimeout(() => setToast("") , 1800);
  };

  // 新增：加载插件信息
  const loadPluginInfo = async (pluginName: string) => {
    try {
      const info = await invokeWithLog<any>("get_plugin_info", { hud: pluginName });
      setPluginInfo(info);
    } catch (e) {
      console.error("Failed to load plugin info:", e);
      setPluginInfo(null);
    }
  };

  // 新增：处理插件标签鼠标悬停
  const handlePluginHover = (pluginName: string, event: React.MouseEvent) => {
    // 清除之前的隐藏定时器
    if (hideTimeout) {
      clearTimeout(hideTimeout);
      setHideTimeout(null);
    }
    
    setHoveredPlugin(pluginName);
    const rect = event.currentTarget.getBoundingClientRect();
    setTooltipPosition({
      x: rect.left + rect.width / 2,
      y: rect.bottom + 4  // 减少间距，让鼠标更容易移动到tooltip
    });
    loadPluginInfo(pluginName);
  };

  // 新增：处理插件标签鼠标离开
  const handlePluginLeave = () => {
    // 延迟隐藏，给用户时间移动到tooltip
    const timeout = setTimeout(() => {
      setHoveredPlugin(null);
      setPluginInfo(null);
      setHideTimeout(null);
    }, 300); // 300ms延迟
    setHideTimeout(timeout);
  };

  // 新增：处理tooltip鼠标进入
  const handleTooltipEnter = () => {
    // 清除隐藏定时器
    if (hideTimeout) {
      clearTimeout(hideTimeout);
      setHideTimeout(null);
    }
  };

  // 新增：处理tooltip鼠标离开
  const handleTooltipLeave = () => {
    setHoveredPlugin(null);
    setPluginInfo(null);
    setHideTimeout(null);
  };

  // Load monitors on component mount
  useEffect(() => {
    loadMonitors();
  }, []);

  // 清理定时器
  useEffect(() => {
    return () => {
      if (hideTimeout) {
        clearTimeout(hideTimeout);
      }
    };
  }, [hideTimeout]);

  // Load plugins in background after monitors are loaded
  useEffect(() => {
    if (monitors.length > 0) {
      // 延迟加载插件，避免阻塞主界面
      const timer = setTimeout(() => {
        loadPlugins();
      }, 100);
      return () => clearTimeout(timer);
    }
  }, [monitors.length]);

  const loadPlugins = async () => {
    const MAX_RETRIES = 5; // 减少重试次数，因为现在应该能立即获取到插件列表
    const RETRY_DELAY = 200; // 减少延迟时间
    
    for (let attempt = 1; attempt <= MAX_RETRIES; attempt++) {
      try {
        console.log(`[plugins] Loading attempt ${attempt}/${MAX_RETRIES}`);
        const items = await invokeWithLog<string[]>("list_plugins");
        
        // 检查是否获取到了插件列表
        if (items && items.length > 0) {
          console.log(`[plugins] Successfully loaded ${items.length} plugins:`, items);
          setPlugins(items);
          // 确保 activeHud 有效：若不在列表中则切换为第一个插件
          setActiveHud((prev) => (items.includes(prev) ? prev : (items[0] ?? "default")));
          return; // 成功获取，退出重试循环
        } else {
          console.log(`[plugins] Attempt ${attempt}: No plugins found, retrying...`);
        }
      } catch (e) {
        console.error(`[plugins] Attempt ${attempt} failed:`, e);
      }
      
      // 如果不是最后一次尝试，等待后重试
      if (attempt < MAX_RETRIES) {
        console.log(`[plugins] Waiting ${RETRY_DELAY}ms before retry...`);
        await new Promise(resolve => setTimeout(resolve, RETRY_DELAY));
      }
    }
    
    // 所有重试都失败了，使用默认插件
    console.error("[plugins] All retry attempts failed, using default plugin");
    setPlugins(["default"]);
    setActiveHud("default");
  };

  // 全局监听 frame_info（与具体显示器无关）
  useEffect(() => {
    const un1 = listen<string>('toast', (event) => {
      const msg = (event as any).payload as string;
      showToast(msg || '');
    });
    const unlisten = listen<Rect[]>("frame_info", (event) => {
      const payload = (event as any).payload as unknown;
      const rects = Array.isArray(payload) ? (payload as Rect[]) : [];
      setFaceRects(rects);
    });
    
    return () => {
      (un1 as any).then((fn: any) => fn()).catch((err: any) => console.error('Failed to cleanup toast listener', err));
      (unlisten as any).then((fn: any) => fn()).catch((err: any) => console.error("Failed to cleanup frame_info listener", err));
    };
  }, []);

  useEffect(() => {
    const unlisten = listen<FaceAngleItem[]>("frame_info_angle", (event) => {
      const payload = (event as any).payload as unknown;
      const items = Array.isArray(payload) ? (payload as FaceAngleItem[]) : [];
      const sanitized = items.map((it) => ({
        x: Math.round(Number((it as any).x) || 0),
        y: Math.round(Number((it as any).y) || 0),
        width: Math.max(1, Math.round(Number((it as any).width) || 0)),
        height: Math.max(1, Math.round(Number((it as any).height) || 0)),
        angle: Number((it as any).angle) || 0,
      }));
      setFaceAngles(sanitized);
    });
    return () => {
      (unlisten as any).then((fn: any) => fn()).catch((err: any) => console.error("Failed to cleanup frame_info_angle listener", err));
    };
  }, []);

  // 全局监听 image 事件并绘制到画布（选择运行集中第一个显示器位置）
  useEffect(() => {
    const draw = (img: ImagePayload) => {
      const canvas = imageCanvasRef.current;
      if (!canvas) return;
      const ctx = canvas.getContext('2d');
      if (!ctx) return;
      const { width, height, data } = img;
      if (canvas.width !== width || canvas.height !== height) {
        canvas.width = width;
        canvas.height = height;
      }
      const src = data as number[];
      const rgba = new Uint8ClampedArray(width * height * 4);
      // Convert BGRA -> RGBA
      for (let i = 0, j = 0; i < src.length; i += 4, j += 4) {
        const b = src[i];
        const g = src[i + 1];
        const r = src[i + 2];
        const a = src[i + 3];
        rgba[j] = r;
        rgba[j + 1] = g;
        rgba[j + 2] = b;
        rgba[j + 3] = a;
      }
      const imageData = new ImageData(rgba, width, height);
      ctx.putImageData(imageData, 0, 0);
    };

    const unlistenPromise = listen<ImagePayload>("image", (event) => {
      const payload = (event as any).payload as unknown as ImagePayload;
      draw(payload);
    });
    return () => {
      (unlistenPromise as any).then((fn: any) => fn()).catch((err: any) => console.error("Failed to cleanup image listener", err));
    };
  }, []);

  // Measure viewport size for scaling
  useEffect(() => {
    // 初始化窗口最大化状态，并监听尺寸变化以同步按钮图标（支持双击标题栏等外部变化）
    const win = getCurrentWindow();
    win.isMaximized().then(setIsMaximized).catch(() => {});
    const unlistenPromise = (win as any).listen?.('tauri://resize', async () => {
      try { setIsMaximized(await win.isMaximized()); } catch {}
    });
    return () => { (unlistenPromise as any)?.then?.((f: any) => f()); };
  }, []);

  // Measure viewport size for scaling
  useEffect(() => {
    const updateSize = () => {
      if (viewportRef.current) {
        const rect = viewportRef.current.getBoundingClientRect();
        setViewportSize({ width: rect.width, height: rect.height });
      }
    };
    updateSize();
    window.addEventListener('resize', updateSize);
    return () => window.removeEventListener('resize', updateSize);
  }, [monitors.length]);

  const loadMonitors = async () => {
    try {
      const monitorList = await invokeWithLog<MonitorInfo[]>("get_monitors");
      setMonitors(monitorList);
      console.log("Loaded monitors:", monitorList);
    } catch (error) {
      console.error("Failed to load monitors:", error);
    }
  };

  const toggleMonitor = async (monitor: MonitorInfo) => {
    try {
      const currentPlugin = monitorPlugins[monitor.id];
      const isRunning = currentPlugin !== undefined;
      
      if (isRunning) {
        // 停止当前插件的监控
        await invokeWithLog("stop_monitoring", { monitor, hud: currentPlugin });
        setMonitorPlugins((prev) => {
          const next = { ...prev };
          delete next[monitor.id];
          return next;
        });
      } else {
        // 启动前检查插件是否 ready
        const hud = plugins.includes(activeHud) ? activeHud : (plugins[0] ?? "default");
        const ready = await invokeWithLog<boolean>("is_plugin_ready", { hud });
        if (!ready) {
          showToast("Plugin not ready, initializing environment, please try again later");
          return;
        }
        
        // 如果该显示器已经有其他插件在运行，先停止它们
        if (currentPlugin && currentPlugin !== hud) {
          try {
            await invokeWithLog("stop_monitoring", { monitor, hud: currentPlugin });
            console.log(`Stopped plugin ${currentPlugin} on monitor ${monitor.id} before starting ${hud}`);
          } catch (e) {
            console.error(`Failed to stop plugin ${currentPlugin} on monitor ${monitor.id}:`, e);
          }
        }
        
        // 启动新插件
        await invokeWithLog("start_monitoring", { monitor, hud });
        setMonitorPlugins((prev) => ({
          ...prev,
          [monitor.id]: hud
        }));
        
        showToast(`Monitor ${monitor.id + 1} started plugin: ${hud}`);
      }
    } catch (e) {
      console.error('toggleMonitor failed', e);
      showToast(`Operation failed: ${e instanceof Error ? e.message : 'Unknown error'}`);
    }
  };

  // Compute virtual desktop bounds and scaling
  const bounds = (() => {
    if (monitors.length === 0) {
      return { minX: 0, minY: 0, width: 1, height: 1 };
    }
    const minX = Math.min(...monitors.map((m: MonitorInfo) => m.x));
    const minY = Math.min(...monitors.map((m: MonitorInfo) => m.y));
    const maxX = Math.max(...monitors.map((m: MonitorInfo) => m.x + m.width));
    const maxY = Math.max(...monitors.map((m: MonitorInfo) => m.y + m.height));
    return { minX, minY, width: Math.max(1, maxX - minX), height: Math.max(1, maxY - minY) };
  })();

  const scale = Math.min(
    viewportSize.width / bounds.width,
    viewportSize.height / bounds.height
  );
  const scaledTotalWidth = bounds.width * scale;
  const scaledTotalHeight = bounds.height * scale;
  const offsetX = (viewportSize.width - scaledTotalWidth) / 2;
  const offsetY = (viewportSize.height - scaledTotalHeight) / 2;

  // 新增：检查滚动状态
  const checkScrollState = () => {
    const tabsContainer = pluginTabsRef.current;
    if (!tabsContainer) return;
    
    setCanScrollLeft(tabsContainer.scrollLeft > 0);
    setCanScrollRight(
      tabsContainer.scrollLeft < tabsContainer.scrollWidth - tabsContainer.clientWidth
    );
  };

  // 新增：滚动到指定方向
  const scrollTabs = (direction: 'left' | 'right') => {
    const tabsContainer = pluginTabsRef.current;
    if (!tabsContainer) return;
    
    const scrollAmount = 200; // 每次滚动的像素数
    const newScrollLeft = direction === 'left' 
      ? tabsContainer.scrollLeft - scrollAmount
      : tabsContainer.scrollLeft + scrollAmount;
    
    tabsContainer.scrollTo({
      left: newScrollLeft,
      behavior: 'smooth'
    });
  };

  // 新增：监听滚动事件以更新箭头状态
  useEffect(() => {
    const tabsContainer = pluginTabsRef.current;
    if (!tabsContainer) return;
    
    checkScrollState();
    tabsContainer.addEventListener('scroll', checkScrollState);
    
    return () => {
      tabsContainer.removeEventListener('scroll', checkScrollState);
    };
  }, [plugins]);

  // 新增：监听窗口大小变化以更新滚动状态
  useEffect(() => {
    const handleResize = () => {
      setTimeout(checkScrollState, 100); // 延迟检查，确保DOM更新完成
    };
    
    window.addEventListener('resize', handleResize);
    return () => window.removeEventListener('resize', handleResize);
  }, []);

  return (
    <div className="app">
      <PythonInstallationProgress />

      <main className="app-main">
        <div className="workspace">
        {/* 自定义标题栏：左标题 + 中间 Tabs + 右侧窗口按钮 */}
        <div className="titlebar">
          <div className="title">
            <img src={iconSvg} alt="Screen HUD" className="title-icon" />
            Screen HUD
          </div>
          <div className="plugin-tabs-container">
            {/* 左滚动箭头 */}
            {canScrollLeft && (
              <button 
                className="scroll-arrow scroll-left"
                onClick={() => scrollTabs('left')}
                aria-label="Scroll left"
                title="Scroll left"
              >
                ‹
              </button>
            )}
            
            {/* 插件标签区域 */}
            <div className="plugin-tabs" ref={pluginTabsRef}>
              {plugins.map((name: any) => (
                <button
                  key={name}
                  className={name === activeHud ? 'tab active' : 'tab'}
                  onClick={() => setActiveHud(name)}
                  onMouseEnter={(e) => handlePluginHover(name, e)}
                  onMouseLeave={handlePluginLeave}
                >{name}</button>
              ))}
            </div>
            
            {/* 右滚动箭头 */}
            {canScrollRight && (
              <button 
                className="scroll-arrow scroll-right"
                onClick={() => scrollTabs('right')}
                aria-label="Scroll right"
                title="Scroll right"
              >
                ›
              </button>
            )}
          </div>
          <div className="window-controls">
            <button className="win-btn minimize" onClick={handleMinimize} aria-label="Minimize">–</button>
            <button className="win-btn maximize" onClick={handleMaximize} aria-label={isMaximized ? "Restore" : "Maximize"}>
              {isMaximized ? '❐' : '□'}
            </button>
            <button className="win-btn close" onClick={handleClose} aria-label="Close">×</button>
          </div>
        </div>
        
        <section className="monitor-section">
          <div className="display-viewport" ref={viewportRef}>
          <div className="display-canvas" style={{ width: `${viewportSize.width}px`, height: `${viewportSize.height}px` }}>
            {monitors.map((m: MonitorInfo) => {
              const left = offsetX + (m.x - bounds.minX) * scale;
              const top = offsetY + (m.y - bounds.minY) * scale;
              const width = m.width * scale;
              const height = m.height * scale;
              const isRunning = monitorPlugins[m.id] !== undefined;
              return (
                <div
                  key={m.id}
                  className={`display-monitor ${isRunning ? 'selected' : ''}`}
                  style={{ left, top, width, height }}
                  onClick={() => toggleMonitor(m)}
                  title={`Position(${m.x}, ${m.y}) Size ${m.width}×${m.height} Scale ${m.scale_factor}${isRunning ? `\nRunning plugin: ${monitorPlugins[m.id]}` : ''}`}
                >
                  <div className="display-label">{m.id + 1}</div>
                  {isRunning && (
                    <div className="plugin-label">{monitorPlugins[m.id]}</div>
                  )}
                </div>
              );
            })}

            {/* 显示第一个运行中的显示器画面 */}
            {(() => {
              const firstId = Array.from(runningSet)[0];
              const sel = monitors.find((mm: MonitorInfo) => mm.id === firstId);
              if (!sel) return null as any;
              const left = offsetX + (sel.x - bounds.minX) * scale;
              const top = offsetY + (sel.y - bounds.minY) * scale;
              const width = sel.width * scale;
              const height = sel.height * scale;
              return (
                <canvas
                  ref={imageCanvasRef}
                  style={{ position: 'absolute', left, top, width, height, pointerEvents: 'none' }}
                />
              );
            })()}

            {/* 覆盖层基于第一个运行中的显示器 */}
            {(() => {
              const firstId = Array.from(runningSet)[0];
              const sel = monitors.find((mm: MonitorInfo) => mm.id === firstId);
              if (!sel) return null as any;
              return faceAngles.map((it: FaceAngleItem, idx: number) => {
              const cx = offsetX + (sel.x - bounds.minX + it.x + it.width / 2) * scale;
              const cy = offsetY + (sel.y - bounds.minY + it.y + it.height / 2) * scale;
              const width = it.width * scale;
              const height = it.height * scale;
              const angle = it.angle; // degrees, CCW
              // 以中心为旋转基点：translate(center) -> rotate(angle) -> translate(-w/2,-h/2)
              const transform = `translate(${cx}px, ${cy}px) rotate(${angle}deg) translate(${-width/2}px, ${-height/2}px)`;
              return (
                <div
                  key={`face-rot-${idx}`}
                  style={{
                    position: 'absolute',
                    left: 0,
                    top: 0,
                    width,
                    height,
                    border: '2px solid #4caf50',
                    boxSizing: 'border-box',
                    pointerEvents: 'none',
                    transform,
                    transformOrigin: 'top left',
                  }}
                  title={`face ${idx+1}: (${it.x}, ${it.y}, ${it.width}x${it.height}), angle=${angle.toFixed(1)}°`}
                />
              );
            });})()}
            {/* 兼容：当没有 angle 事件（例如无目标库）时，仍显示无旋转矩形 */}
            {(() => {
              const firstId = Array.from(runningSet)[0];
              const sel = monitors.find((mm: MonitorInfo) => mm.id === firstId);
              if (!sel) return null as any;
              if (faceAngles.length > 0) return null as any;
              return faceRects.map((r: Rect, idx: number) => {
              const left = offsetX + (sel.x - bounds.minX + r.x) * scale;
              const top = offsetY + (sel.y - bounds.minY + r.y) * scale;
              const width = r.width * scale;
              const height = r.height * scale;
              return (
                <div
                  key={`face-${idx}`}
                  style={{
                    position: 'absolute',
                    left,
                    top,
                    width,
                    height,
                    border: '2px solid #ff5252',
                    boxSizing: 'border-box',
                    pointerEvents: 'none',
                  }}
                  title={`face ${idx+1}: (${r.x}, ${r.y}, ${r.width}x${r.height})`}
                />
              );
            });})()}
          </div>
        </div>
        </section>
        </div>
      </main>

      {toast && (<div className="toast">{toast}</div>)}
      
      {/* 插件信息悬停提示 */}
      {hoveredPlugin && pluginInfo && (
        <div 
          className="plugin-tooltip"
          style={{
            position: 'fixed',
            left: tooltipPosition.x,
            top: tooltipPosition.y,
            transform: 'translateX(-50%)',
            zIndex: 1000,
            pointerEvents: 'auto'
          }}
          onMouseEnter={handleTooltipEnter}
          onMouseLeave={handleTooltipLeave}
        >
          <div className="tooltip-content">
            <PluginInfoDisplay data={pluginInfo} />
          </div>
        </div>
      )}
    </div>
  );
}

export default App;
