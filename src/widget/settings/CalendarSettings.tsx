import { useEffect, useState } from "react";
import { clearIcsUrl, getCalendarStatus, setIcsUrl, type CalendarStatus } from "../../api/calendar";
import { getSettings, setCalendarRefreshTimes } from "../../api/settings";

/** 실패 종류 코드 → 사용자 문구. */
export function failText(code: string): string {
  if (code.startsWith("http:")) return `서버 응답 오류(${code.slice(5)})`;
  const map: Record<string, string> = {
    noUrl: "주소 없음",
    network: "인터넷 연결 실패",
    timeout: "시간 초과",
    tooLarge: "파일이 너무 큼",
    notIcs: "파일 형식 오류",
    keyring: "자격 증명 오류",
    io: "저장 실패",
  };
  return map[code] ?? code;
}

/** "마지막 갱신 HH:MM · 성공" / "· 실패 (원인)". 시도 기록이 없으면 null. */
function lastLine(s: CalendarStatus): string | null {
  const when = s.lastError ? s.lastAttempt : s.lastSuccess;
  if (!when && !s.lastError) return null;
  const hhmm = when ? `${when.slice(11, 16)} ` : "";
  return s.lastError ? `마지막 갱신 ${hhmm}· 실패 (${failText(s.lastError)})` : `마지막 갱신 ${hhmm}· 성공`;
}

type Message = { text: string; error: boolean } | null;

/** ⚙ 설정 패널의 "캘린더" 묶음: ICS 주소(가린 입력, 다시 보여 주지 않음)·갱신 시각 2개. */
export function CalendarSettings() {
  const [status, setStatus] = useState<CalendarStatus | null>(null);
  const [url, setUrl] = useState("");
  const [urlMsg, setUrlMsg] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [times, setTimes] = useState<[string, string] | null>(null);
  const [timesMsg, setTimesMsg] = useState<Message>(null);
  const [loadError, setLoadError] = useState<string | null>(null);

  // 패널이 열릴 때마다(= 마운트) 다시 부른다
  useEffect(() => {
    let alive = true;
    Promise.all([getCalendarStatus(), getSettings()])
      .then(([st, s]) => {
        if (!alive) return;
        setStatus(st);
        const [a = "08:00", b = "12:00"] = s.calendarRefreshTimes;
        setTimes([a, b]);
      })
      .catch((e) => alive && setLoadError(`캘린더 설정을 불러오지 못했어요: ${e}`));
    return () => {
      alive = false;
    };
  }, []);

  async function save() {
    setBusy(true);
    setUrlMsg(null);
    try {
      setStatus(await setIcsUrl(url));
      setUrl(""); // 저장한 주소는 다시 보여 주지 않는다
    } catch (e) {
      setUrlMsg(failText(String(e))); // Rust 문구는 고정 문구 또는 종류 코드뿐(주소 없음)
    } finally {
      setBusy(false);
    }
  }

  async function clear() {
    setBusy(true);
    setUrlMsg(null);
    try {
      setStatus(await clearIcsUrl());
    } catch (e) {
      setUrlMsg(failText(String(e)));
    } finally {
      setBusy(false);
    }
  }

  async function applyTimes() {
    if (!times) return;
    try {
      await setCalendarRefreshTimes(times);
      setTimesMsg({ text: "적용했어요", error: false });
    } catch (e) {
      setTimesMsg({ text: String(e), error: true });
    }
  }

  const line = status && lastLine(status);

  return (
    <section className="settings-group">
      <h3>캘린더</h3>
      {loadError && <p className="section-error">{loadError}</p>}
      {status && (
        <>
          <div className="settings-row">
            <span>ICS 주소</span>
            {status.hasUrl ? <span className="settings-ok">● 저장됨</span> : <span className="section-empty">저장 안 됨</span>}
          </div>
          <div className="settings-row">
            <input
              type="password"
              autoComplete="off"
              spellCheck={false}
              aria-label="ICS 주소"
              className="section-input settings-url"
              placeholder={status.hasUrl ? "바꾸려면 새 주소를 붙여 넣으세요" : "구글 캘린더 iCal 비공개 주소"}
              value={url}
              onChange={(e) => setUrl(e.target.value)}
            />
            <button className="section-button" aria-label="ICS 주소 저장" onClick={save} disabled={busy || url.trim() === ""}>
              저장
            </button>
            {status.hasUrl && (
              <button className="section-button" aria-label="ICS 주소 지우기" onClick={clear} disabled={busy}>
                지우기
              </button>
            )}
          </div>
          {busy && <p className="settings-hint">일정을 받는 중…</p>}
          {urlMsg && <p className="section-error">{urlMsg}</p>}
          {line && <p className={status.lastError ? "section-error" : "settings-hint"}>{line}</p>}
        </>
      )}
      {times && (
        <>
          <div className="settings-row">
            <span>갱신 시각</span>
            <input
              type="text"
              aria-label="갱신 시각 1"
              className="section-input settings-time"
              placeholder="HH:MM"
              value={times[0]}
              onChange={(e) => setTimes([e.target.value, times[1]])}
            />
            <input
              type="text"
              aria-label="갱신 시각 2"
              className="section-input settings-time"
              placeholder="HH:MM"
              value={times[1]}
              onChange={(e) => setTimes([times[0], e.target.value])}
            />
            <button className="section-button" aria-label="갱신 시각 적용" onClick={applyTimes}>
              적용
            </button>
          </div>
          {timesMsg && <p className={timesMsg.error ? "section-error" : "settings-ok"}>{timesMsg.text}</p>}
          <p className="settings-hint">하루 두 번 받아요(HH:MM). 앱을 켤 때도 한 번 받아요.</p>
        </>
      )}
    </section>
  );
}
