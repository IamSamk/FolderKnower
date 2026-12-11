// What a piece of on-screen code looks like: the live preview when one is registered,
// otherwise a sketch of only its own elements (the button, the search field), not the page.

import { useEffect, useState } from "react";
import type { UiElement } from "../../gen";
import { type PreviewAsset, usePreview } from "../../lib/preview";

function Sketch({ el, on }: { el: UiElement; on?: boolean }) {
  const label = el.label ?? el.name ?? `<${el.tag}>`;
  const cls = `ak-peek-el ${on ? "on" : ""}`;
  switch (el.tag) {
    case "input":
    case "textarea":
      return <div className={`${cls} ak-peek-input`}>{label}</div>;
    case "select":
      return <div className={`${cls} ak-peek-input`}>{label} ▾</div>;
    case "a":
    case "Link":
      return <span className={`${cls} ak-peek-link`}>{label}</span>;
    case "form":
      return <div className={`${cls} ak-peek-form`}>form · {el.event ?? "submit"}</div>;
    default:
      return <div className={`${cls} ak-peek-button`}>{label}</div>;
  }
}

export function ScreenPeek({
  id,
  fileId,
  elements,
  activeId,
  max = 5,
}: {
  id: string;
  fileId: string;
  elements: UiElement[];
  activeId?: string;
  max?: number;
}) {
  const provider = usePreview((s) => s.provider);
  const [asset, setAsset] = useState<PreviewAsset | null>(null);
  useEffect(() => {
    setAsset(null);
    if (!provider) return;
    let live = true;
    Promise.resolve(provider({ id, fileId, elements }))
      .then((a) => live && setAsset(a))
      .catch(() => live && setAsset(null));
    return () => {
      live = false;
    };
  }, [provider, id, fileId, elements]);

  if (asset?.kind === "image")
    return <img className="ak-peek-img" src={asset.src} alt={asset.alt ?? "rendered component"} />;
  if (asset?.kind === "url")
    return <iframe className="ak-peek-frame" src={asset.url} title="rendered component" />;
  const shown = [...elements].sort((a, b) => a.line - b.line).slice(0, max);
  if (!shown.length) return null;
  return (
    <div className="ak-peek-sketch">
      {shown.map((u) => (
        <Sketch key={u.id} el={u} on={u.id === activeId} />
      ))}
      {elements.length > max && (
        <span className="ak-muted text-[11px]">+{elements.length - max} more</span>
      )}
    </div>
  );
}
