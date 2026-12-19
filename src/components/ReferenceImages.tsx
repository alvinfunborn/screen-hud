import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import type { Plugin } from "../host";
import { zh, tr } from "../i18n";

async function thumbnail(file: File) {
  if (!["image/png", "image/jpeg"].includes(file.type) || file.size > 10 * 1024 * 1024)
    throw Error(zh ? "请选择不超过 10 MB 的 JPG 或 PNG。" : "Choose a JPG or PNG up to 10 MB.");
  const image = await createImageBitmap(file);
  try {
    const ratio = Math.min(1, 480 / Math.max(image.width, image.height));
    const canvas = document.createElement("canvas");
    canvas.width = Math.max(1, Math.round(image.width * ratio));
    canvas.height = Math.max(1, Math.round(image.height * ratio));
    canvas.getContext("2d")!.drawImage(image, 0, 0, canvas.width, canvas.height);
    return canvas.toDataURL("image/jpeg", 0.84).split(",")[1];
  } finally {
    image.close();
  }
}

export function ReferenceImages({
  p,
  running,
  locked,
  onBusy,
}: {
  p: Plugin;
  running: boolean;
  locked: boolean;
  onBusy: (b: boolean) => void;
}) {
  const input = useRef<HTMLInputElement>(null);
  const [count, setCount] = useState<number>();
  const [error, fail] = useState("");
  const update = (images?: string[]) =>
    invoke<number>("host", { request: { op: "references", plugin: p.name, digest: p.digest, images } });
  useEffect(() => {
    let live = true;
    void update()
      .then((n) => {
        if (live) setCount(n);
      })
      .catch((e) => {
        if (live) fail(tr(String(e)));
      });
    return () => {
      live = false;
    };
  }, [p.digest]);
  const replace = async (files: File[]) => {
    fail("");
    onBusy(true);
    try {
      if (files.length > 8) throw Error(zh ? "最多选择 8 张图片。" : "Choose up to 8 images.");
      const images = [];
      for (const file of files) images.push(await thumbnail(file));
      setCount(await update(images));
    } catch (e) {
      fail(tr(String(e)));
    } finally {
      onBusy(false);
    }
  };
  return (
    <fieldset disabled={running || locked}>
      <legend>
        {zh ? "参考图片（可选）" : "Reference images (optional)"} · {count ?? "…"}/8
      </legend>
      <p>
        {running
          ? zh
            ? "请先停止使用该插件的实例。"
            : "Stop all instances of this plugin to edit images."
          : zh
            ? "缩略图保存在本机，供该版本的所有场景使用。更改立即生效，取消编辑不会撤销。"
            : "Thumbnails stay on this PC for all scenes using this version. Changes take effect immediately, even if you cancel editing."}
      </p>
      <input
        type="file"
        ref={input}
        hidden
        multiple
        accept="image/jpeg,image/png"
        onChange={(e) => {
          const files = Array.from(e.target.files ?? []);
          e.target.value = "";
          if (files.length) void replace(files);
        }}
      />
      <button type="button" onClick={() => input.current?.click()}>
        {count ? (zh ? "替换全部" : "Replace all") : zh ? "选择图片" : "Choose images"}
      </button>
      <button type="button" disabled={count === 0} onClick={() => void replace([])}>
        {zh ? "清空图片" : "Clear images"}
      </button>
      {error && (
        <p className="warn" role="alert">
          {error}
        </p>
      )}
    </fieldset>
  );
}
