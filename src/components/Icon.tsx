const paths = {
  settings:
    "M3 7h4m4 0h10M3 17h10m4 0h4M11 7a2 2 0 1 1-4 0 2 2 0 1 1 4 0M17 17a2 2 0 1 1-4 0 2 2 0 1 1 4 0",
  discover: "M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0M16 8l-2.5 5.5L8 16l2.5-5.5z",
  html: "M12 2v5m0 10v5M2 12h5m10 0h5M19 12a7 7 0 1 1-14 0 7 7 0 0 1 14 0",
  folder: "M3 6V4h7l2 3h9v12H3zM3 10h18",
  play: "M6 4l14 8-14 8z",
  pause: "M8 5v14m8-14v14",
  stop: "M5 5h14v14H5z",
  show: "M2 12Q12 -3 22 12Q12 27 2 12ZM15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0",
  hide: "M3 3l18 18M3 9l-1 3q5 7 12 6M9 6q7-2 13 6l-2 3",
  plus: "M12 5v14M5 12h14",
  Clock: "M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0M12 6v6l4 2",
  RegionProbe: "M3 8V3h5m8 0h5v5M3 16v5h5m8 0h5v-5M8 12h8m-4-4v8",
  ColorAlert: "M2 12h5l3-8 4 16 3-8h5",
  InspectPoint: "M12 3Q-3 20 12 21Q27 20 12 3M8 15l2 2",
  more: "M5 12h1m5 0h1m5 0h1",
  up: "M5 15l7-7 7 7",
  down: "M5 9l7 7 7-7",
  logo: "M3 9V4h5m8 0h5v5M3 15v5h5m8 0h5v-5M7 12h10m-5-5v10",
  info: "M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0M12 11v5m0-9v.3",
  refresh: "M20 10a8 8 0 1 0-.6 6M20 5v5h-5",
  monitor: "M3 4h18v13H3zM8 21h8m-4-4v4",
  close: "M5 5l14 14M19 5 5 19",
  minimize: "M4 12h16",
  maximize: "M5 5h14v14H5z",
  restore: "M4 8h12v12H4zM8 8V4h12v12h-4",
  plugin: "M12 2 3 7v10l9 5 9-5V7zM3 7l9 5 9-5m-9 5v10",
  FaceMask: "M3 6l9-3 9 3v6q0 6-9 10-9-4-9-10zM7 10l3 1m4 0 3-1",
  FaceRecognition: "M3 8V3h5m8 0h5v5M3 16v5h5m8 0h5v-5M9 9v1m6-1v1m-6 5q3 3 6 0",
  HelloWorld: "M8 7l-5 5 5 5m8-10 5 5-5 5m-3-13-2 16",
  cursor: "M4 3l6 17 3-7 7-3zM14 14l6 6",
  check: "M4 12l5 5L20 6",
};

export function Icon({ name }: { name: string }) {
  const path = Object.hasOwnProperty.call(paths, name)
    ? paths[name as keyof typeof paths]
    : paths.plugin;
  return (
    <svg
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d={path} />
    </svg>
  );
}
