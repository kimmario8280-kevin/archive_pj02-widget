import { useEffect, useState } from "react";
import {
  addCalendar,
  getCalendarStatus,
  removeCalendar,
  renameCalendar,
  type CalendarItem,
  type CalendarStatus,
} from "../../api/calendar";
import { CalendarDot } from "../sections/CalendarDot";
import { getSettings, setCalendarRefreshTimes } from "../../api/settings";

/** Rust `calendar::list::MAX_CALENDARS`, `MAX_NAME_CHARS`와 같아야 한다. */
const MAX_CALENDARS = 5;
const NAME_MAX = 10;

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
function lastLine(s: CalendarItem): string | null {
  const when = s.lastError ? s.lastAttempt : s.lastSuccess;
  if (!when && !s.lastError) return null;
  const hhmm = when ? `${when.slice(11, 16)} ` : "";
  return s.lastError ? `마지막 갱신 ${hhmm}· 실패 (${failText(s.lastError)})` : `마지막 갱신 ${hhmm}· 성공`;
}

type Message = { text: string; error: boolean } | null;

/** ⚙ 설정 패널의 "캘린더" 묶음: 캘린더 목록(ICS 주소는 가린 입력, 다시 보여 주지 않음)·갱신 시각 2개. */
export function CalendarSettings() {
  const [status, setStatus] = useState<CalendarStatus | null>(null);
  const [name, setName] = useState("");
  const [url, setUrl] = useState("");
  const [editing, setEditing] = useState<{ id: string; name: string } | null>(null);
  const [listMsg, setListMsg] = useState<string | null>(null);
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

  /** 목록 명령 하나를 실행하고 돌아온 상태로 바꾼다. 성공하면 true. */
  async function run(command: () => Promise<CalendarStatus>): Promise<boolean> {
    setBusy(true);
    setListMsg(null);
    try {
      setStatus(await command());
      return true;
    } catch (e) {
      setListMsg(failText(String(e))); // Rust 문구는 고정 문구 또는 종류 코드뿐(주소 없음)
      return false;
    } finally {
      setBusy(false);
    }
  }

  async function add() {
    const ok = await run(() => addCalendar(name, url));
    setUrl(""); // 주소는 성공·실패와 상관없이 남기지 않는다
    if (ok) setName("");
  }

  async function rename() {
    if (!editing) return;
    if (await run(() => renameCalendar(editing.id, editing.name))) setEditing(null);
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

  return (
    <section className="settings-group">
      <h3>캘린더</h3>
      {loadError && <p className="section-error">{loadError}</p>}
      {status && (
        <>
          <ul className="settings-calendars">
            {status.calendars.map((c) => {
              const line = lastLine(c);
              return (
                <li key={c.id} className="settings-row">
                  <CalendarDot color={c.color} name={c.name} />
                  {editing?.id === c.id ? (
                    <>
                      <input
                        type="text"
                        aria-label="새 이름"
                        className="section-input settings-url"
                        maxLength={NAME_MAX}
                        autoFocus
                        value={editing.name}
                        onChange={(e) => setEditing({ id: c.id, name: e.target.value })}
                        onKeyDown={(e) => e.key === "Enter" && !e.nativeEvent.isComposing && !busy && rename()}
                      />
                      <button className="section-button" onClick={rename} disabled={busy}>
                        저장
                      </button>
                      <button className="section-button" onClick={() => setEditing(null)}>
                        취소
                      </button>
                    </>
                  ) : (
                    <>
                      <span className="settings-calendar-name">{c.name}</span>
                      <span className={c.lastError ? "section-error" : "settings-hint"}>{line}</span>
                      <button
                        className="section-button"
                        aria-label={`${c.name} 이름 바꾸기`}
                        onClick={() => setEditing({ id: c.id, name: c.name })}
                        disabled={busy}
                      >
                        이름 바꾸기
                      </button>
                      <button
                        className="section-button"
                        aria-label={`${c.name} 지우기`}
                        onClick={() => run(() => removeCalendar(c.id))}
                        disabled={busy}
                      >
                        지우기
                      </button>
                    </>
                  )}
                </li>
              );
            })}
          </ul>
          {status.calendars.length < MAX_CALENDARS ? (
            <div className="settings-row">
              <input
                type="text"
                aria-label="캘린더 이름"
                className="section-input settings-name"
                placeholder="이름"
                maxLength={NAME_MAX}
                value={name}
                onChange={(e) => setName(e.target.value)}
              />
              <input
                type="password"
                autoComplete="off"
                spellCheck={false}
                aria-label="ICS 주소"
                className="section-input settings-url"
                placeholder="구글 캘린더 iCal 비공개 주소"
                value={url}
                onChange={(e) => setUrl(e.target.value)}
              />
              <button
                className="section-button"
                aria-label="캘린더 추가"
                onClick={add}
                disabled={busy || name.trim() === "" || url.trim() === ""}
              >
                추가
              </button>
            </div>
          ) : (
            <p className="settings-hint">5개까지 넣을 수 있어요</p>
          )}
          {busy && <p className="settings-hint">처리 중…</p>}
          {listMsg && <p className="section-error">{listMsg}</p>}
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
