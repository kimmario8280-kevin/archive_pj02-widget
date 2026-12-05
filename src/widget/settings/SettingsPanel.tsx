import { useEffect, useRef, useState, type MouseEvent } from "react";
import {
  applyWindow,
  getHotkeyStatus,
  getSettings,
  listMonitors,
  setHotkey,
  setHotkeyRecording,
  type Anchor,
  type HotkeyStatus,
  type MonitorView,
} from "../../api/settings";
import { CalendarSettings } from "./CalendarSettings";
import { OpacitySettings } from "./OpacitySettings";
import { comboFromEvent, formatCombo } from "./hotkey";
import "../sections/sections.css";
import "./SettingsPanel.css";

/** 위젯 최소 크기 (Rust `settings::MIN_WINDOW`와 같음). */
const MIN_W = 400;
const MIN_H = 300;

/** 자리 라디오 5개. `cell`은 3×3 미리보기 칸 위치(CSS grid-area). */
const ANCHORS: { value: Anchor; label: string; cell: string }[] = [
  { value: "topLeft", label: "왼쪽 위", cell: "1 / 1" },
  { value: "topRight", label: "오른쪽 위", cell: "1 / 3" },
  { value: "center", label: "가운데", cell: "2 / 2" },
  { value: "bottomLeft", label: "왼쪽 아래", cell: "3 / 1" },
  { value: "bottomRight", label: "오른쪽 아래", cell: "3 / 3" },
];

/** `\\.\DISPLAY1` → `DISPLAY1` (화면 표시용). */
const shortName = (name: string | null) => (name ? name.replace(/^\\\\\.\\/, "") : "이름 없는 모니터");

type Message = { text: string; error: boolean } | null;

interface Form {
  monitor: string; // "" = 주 모니터 (자동)
  anchor: Anchor;
  width: string;
  height: string;
}

export function SettingsPanel({
  onClose,
  opacity,
  onOpacityChange,
}: {
  onClose: () => void;
  opacity: number;
  onOpacityChange: (v: number) => void;
}) {
  const [monitors, setMonitors] = useState<MonitorView[] | null>(null);
  const [savedMonitor, setSavedMonitor] = useState<string | null>(null);
  const [form, setForm] = useState<Form | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [result, setResult] = useState<Message>(null);
  const [applying, setApplying] = useState(false);

  const [status, setStatus] = useState<HotkeyStatus | null>(null);
  const [recording, setRecording] = useState(false);
  const [hotkeyMsg, setHotkeyMsg] = useState<string | null>(null);
  const recordingRef = useRef(false);
  recordingRef.current = recording;
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;

  // 열릴 때마다 세 명령을 다시 부른다 (모니터 연결·단축키 상태가 바뀌었을 수 있음)
  useEffect(() => {
    let alive = true;
    Promise.all([getSettings(), listMonitors(), getHotkeyStatus()])
      .then(([s, m, h]) => {
        if (!alive) return;
        setMonitors(m);
        setSavedMonitor(s.window.monitor);
        setForm({
          monitor: s.window.monitor ?? "",
          anchor: s.window.anchor,
          width: String(s.window.width),
          height: String(s.window.height),
        });
        setStatus(h);
      })
      .catch((e) => alive && setLoadError(`설정을 불러오지 못했어요: ${e}`));
    return () => {
      alive = false;
    };
  }, []);

  // 녹음 중에 패널이 닫히면 원래 단축키를 다시 등록한다
  useEffect(
    () => () => {
      if (recordingRef.current) resume();
    },
    [],
  );

  function resume() {
    setHotkeyRecording(false).catch((e) => console.error("단축키를 다시 등록하지 못했습니다", e));
  }

  function stopRecording() {
    recordingRef.current = false;
    setRecording(false);
  }

  // 키 입력: 녹음 중이면 새 조합, 아니면 Esc로 닫기
  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if (!recordingRef.current) {
        if (e.key === "Escape") onCloseRef.current();
        return;
      }
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Escape") {
        stopRecording();
        setHotkeyMsg(null);
        resume();
        return;
      }
      const r = comboFromEvent(e);
      if (!r) return; // 수식키만 눌림 → 다음 키를 기다림
      if ("error" in r) {
        setHotkeyMsg(r.error); // 녹음은 계속
        return;
      }
      stopRecording();
      setHotkeyMsg(null);
      setHotkey(r.combo)
        .then(setStatus)
        .catch((err) => {
          setHotkeyMsg(String(err));
          resume(); // 새 키 등록 실패 → 옛 키로 되돌림
        });
    }
    // 녹음 중에 포커스를 잃으면(다른 앱 클릭·Win 키 등) 위젯이 바닥으로 내려가 Esc를 누를 수 없다
    // → 녹음을 끝내고 원래 단축키를 다시 등록한다 (안 그러면 단축키가 꺼진 채 남음).
    function onBlur() {
      if (!recordingRef.current) return;
      stopRecording();
      setHotkeyMsg(null);
      resume();
    }
    window.addEventListener("keydown", onKey);
    window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("blur", onBlur);
    };
  }, []);

  function startRecording() {
    setHotkeyMsg(null);
    recordingRef.current = true;
    setRecording(true);
    setHotkeyRecording(true).catch((e) => {
      stopRecording();
      setHotkeyMsg(String(e));
    });
  }

  function turnOff() {
    setHotkeyMsg(null);
    setHotkey(null)
      .then(setStatus)
      .catch((e) => setHotkeyMsg(String(e)));
  }

  async function apply() {
    if (!form) return;
    const width = Math.round(Number(form.width));
    const height = Math.round(Number(form.height));
    if (!Number.isFinite(width) || !Number.isFinite(height) || width < MIN_W || height < MIN_H) {
      setResult({ text: `크기는 ${MIN_W}×${MIN_H} 이상이어야 해요`, error: true });
      return;
    }
    const monitor = form.monitor === "" ? null : form.monitor;
    setApplying(true);
    try {
      const r = await applyWindow({ monitor, anchor: form.anchor, width, height });
      setForm((f) => f && { ...f, width: String(r.width), height: String(r.height) });
      if (monitor !== null) setSavedMonitor(monitor);
      if (r.saveError) setResult({ text: `옮겼지만 저장하지 못했어요: ${r.saveError}`, error: true });
      else if (r.monitorMissing)
        setResult({ text: `${shortName(monitor)}가 연결되면 그쪽으로 옮겨요`, error: false });
      else if (r.shrunk) setResult({ text: `모니터에 맞게 줄였어요 (${r.width}×${r.height})`, error: false });
      else setResult({ text: "적용했어요", error: false });
    } catch (e) {
      setResult({ text: String(e), error: true });
    } finally {
      setApplying(false);
    }
  }

  function backdrop(e: MouseEvent<HTMLDivElement>) {
    if (e.target === e.currentTarget && !recordingRef.current) onClose();
  }

  const primary = monitors?.find((m) => m.primary);
  const missing =
    savedMonitor !== null && monitors !== null && !monitors.some((m) => m.name === savedMonitor);

  return (
    <div className="settings-overlay" data-testid="settings-overlay" onClick={backdrop}>
      <div className="settings-panel section-body" role="dialog" aria-label="설정">
        <div className="settings-head">
          <h2>설정</h2>
          <button className="settings-close" aria-label="닫기" onClick={onClose}>
            ×
          </button>
        </div>

        {loadError && <p className="section-error">{loadError}</p>}
        {!loadError && !form && <p className="section-empty">불러오는 중…</p>}

        {form && monitors && (
          <section className="settings-group">
            <h3>위치·크기</h3>
            <label className="settings-row">
              <span>모니터</span>
              <select
                aria-label="모니터"
                className="section-input settings-select"
                value={form.monitor}
                onChange={(e) => setForm({ ...form, monitor: e.target.value })}
              >
                <option value="">
                  {primary ? `주 모니터 (자동) — 지금 ${shortName(primary.name)}` : "주 모니터 (자동)"}
                </option>
                {monitors
                  .filter((m) => m.name !== null)
                  .map((m) => (
                    <option key={m.name} value={m.name!}>
                      {`${shortName(m.name)} (${m.width}×${m.height})`}
                    </option>
                  ))}
                {missing && (
                  <option value={savedMonitor!}>{`${shortName(savedMonitor)} (연결 안 됨 — 주 모니터에 표시 중)`}</option>
                )}
              </select>
            </label>

            <div className="settings-row">
              <span>자리</span>
              <div className="anchor-grid" role="radiogroup" aria-label="자리">
                {ANCHORS.map((a) => (
                  <input
                    key={a.value}
                    type="radio"
                    name="anchor"
                    aria-label={a.label}
                    title={a.label}
                    style={{ gridArea: a.cell }}
                    checked={form.anchor === a.value}
                    onChange={() => setForm({ ...form, anchor: a.value })}
                  />
                ))}
              </div>
            </div>

            <div className="settings-row">
              <span>크기</span>
              <input
                type="number"
                aria-label="가로"
                className="section-input settings-num"
                min={MIN_W}
                value={form.width}
                onChange={(e) => setForm({ ...form, width: e.target.value })}
              />
              ×
              <input
                type="number"
                aria-label="세로"
                className="section-input settings-num"
                min={MIN_H}
                value={form.height}
                onChange={(e) => setForm({ ...form, height: e.target.value })}
              />
              <button className="section-button" onClick={apply} disabled={applying}>
                적용
              </button>
            </div>
            {result && <p className={result.error ? "section-error" : "settings-ok"}>{result.text}</p>}
          </section>
        )}

        <OpacitySettings value={opacity} onChange={onOpacityChange} />

        {status && (
          <section className="settings-group">
            <h3>맨 앞 단축키</h3>
            <div className="settings-row">
              {status.hotkey === null ? (
                <span className="section-empty">꺼짐</span>
              ) : (
                <>
                  <span>{`지금: ${formatCombo(status.hotkey)}`}</span>
                  {status.registered ? (
                    <span className="settings-ok">● 등록됨</span>
                  ) : (
                    <span className="section-error">{`● 등록 안 됨: ${status.error ?? ""}`}</span>
                  )}
                </>
              )}
            </div>
            {recording ? (
              <p className="settings-recording">새 키를 누르세요 (Esc 취소)</p>
            ) : (
              <div className="settings-row">
                <button className="section-button" onClick={startRecording}>
                  바꾸기
                </button>
                {status.hotkey !== null && (
                  <button className="section-button" onClick={turnOff}>
                    끄기
                  </button>
                )}
              </div>
            )}
            {hotkeyMsg && <p className="section-error">{hotkeyMsg}</p>}
            <p className="settings-hint">누를 때마다 위젯이 맨 앞 ↔ 바닥으로 바뀌어요.</p>
          </section>
        )}

        {status && <CalendarSettings />}
      </div>
    </div>
  );
}
