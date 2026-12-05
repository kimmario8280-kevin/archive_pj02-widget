import { useState } from "react";
import { setOpacity } from "../../api/settings";

/** 슬라이더 범위. 0.1 미만이면 배경이 사실상 사라져 글자가 바탕화면과 섞인다. */
const MIN = 0.1;
const MAX = 1;
const STEP = 0.05;

/**
 * ⚙ 투명도: 위젯 배경 진하기(글자는 그대로). 끄는 동안 바로 미리 보이고(`onChange`), 값마다 저장한다.
 * 값은 0.05 단위라 한 번 끌 때 저장은 많아야 18번.
 */
export function OpacitySettings({ value, onChange }: { value: number; onChange: (v: number) => void }) {
  const [error, setError] = useState<string | null>(null);

  function change(v: number) {
    onChange(v);
    setError(null);
    setOpacity(v).catch((e) => setError(String(e)));
  }

  return (
    <section className="settings-group">
      <h3>투명도</h3>
      <label className="settings-row">
        <span>배경</span>
        <input
          type="range"
          aria-label="배경 진하기"
          className="settings-range"
          min={MIN}
          max={MAX}
          step={STEP}
          value={value}
          onChange={(e) => change(Number(e.target.value))}
        />
        <span className="settings-percent">{`${Math.round(value * 100)}%`}</span>
      </label>
      {error && <p className="section-error">{error}</p>}
      <p className="settings-hint">왼쪽으로 갈수록 바탕화면이 더 비쳐요. 글자는 그대로예요.</p>
    </section>
  );
}
