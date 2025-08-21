// Lightweight ambient declarations to satisfy TS in development without full type packages
// Modules
declare module "react" {
  export function useState<T = any>(init?: T): [T, (v: T | ((p: T) => T)) => void];
  export function useEffect(cb: any, deps?: any[]): void;
  export function useRef<T = any>(v?: T | null): { current: T | null };
  const React: any;
  export default React;
}

declare module "react/jsx-runtime" {
  export const jsx: any;
  export const jsxs: any;
  export const Fragment: any;
}

declare module "@tauri-apps/api/core" {
  export function invoke<T = any>(cmd: string, args?: any): Promise<T>;
}

declare module "@tauri-apps/api/event" {
  export function listen<T = any>(
    event: string,
    handler: (event: { event: string; payload: T }) => void
  ): Promise<() => void>;
}

// JSX intrinsic elements fallback
declare namespace JSX {
  interface IntrinsicElements {
    [elemName: string]: any;
  }
}

