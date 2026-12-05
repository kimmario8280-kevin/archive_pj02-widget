import { useCallback, useEffect, useState } from "react";
import {
  getCalendarStatus,
  getCalendarView,
  onCalendarUpdated,
  refreshCalendar,
  type CalendarStatus,
  type CalendarView,
  type Day,
} from "../../api/calendar";
import { dayTitle, isEventPast, nextChangeMs, timeLabel } from "./calendarTime";
import "./sections.css";

/** setTimeout 한도(약 24.8일)보다 훨씬 짧게 — 넘으면 그때 다시 계산한다. */
const MAX_WAIT_MS = 24 * 60 * 60 * 1000;

type Tab = "today" | "week";

/** 머리줄 오른쪽: 마지막 성공 "HH:MM", 실패면 " · 실패" (성공 기록이 없으면 "실패"만). */
function updatedLabel(s: CalendarStatus): string {
  const failed = s.lastError !== null;
  if (!s.lastSuccess) return failed ? "실패" : "";
  return s.lastSuccess.slice(11, 16) + (failed ? " · 실패" : "");
}

function DayList({ day, emptyText, now }: { day: Day; emptyText: string; now: Date }) {
  if (!day.known) return <p className="section-empty">일정을 불러오지 못했어요</p>;
  if (day.events.length === 0) return <p className="section-empty">{emptyText}</p>;
  return (
    <ul className="item-list cal-list">
      {day.events.map((e, i) => (
        <li key={i} className={isEventPast(e, now) ? "cal-item is-past" : "cal-item"}>
          <span className="cal-time">{timeLabel(e)}</span>
          <span className="cal-title">{e.title || "(제목 없음)"}</span>
        </li>
      ))}
    </ul>
  );
}

export function CalendarSection() {
  const [view, setView] = useState<CalendarView | null>(null);
  const [status, setStatus] = useState<CalendarStatus | null>(null);
  const [tab, setTab] = useState<Tab>("today");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [tick, setTick] = useState(0); // 일정이 끝나는 시각에 다시 그리기(흐림)

  const load = useCallback(() => {
    Promise.all([getCalendarView(), getCalendarStatus()])
      .then(([v, s]) => {
        setView(v);
        setStatus(s);
        setError(null);
      })
      .catch((e) => setError(String(e)));
  }, []);

  useEffect(load, [load]);

  // 갱신·주소 변경·자정 때 Rust가 알려 준다 (polling 없음).
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let gone = false;
    onCalendarUpdated(load).then((u) => {
      if (gone) u();
      else unlisten = u;
    });
    return () => {
      gone = true;
      unlisten?.();
    };
  }, [load]);

  // 다음 일정이 끝나는 때 한 번만 깨어난다 (타이머 1개, 다시 그릴 때마다 교체).
  useEffect(() => {
    if (!view) return;
    const ms = nextChangeMs([view.today, ...view.week.days], new Date());
    if (ms === null) return;
    const t = setTimeout(() => setTick((n) => n + 1), Math.min(ms + 500, MAX_WAIT_MS));
    return () => clearTimeout(t);
  }, [view, tick]);

  async function refresh() {
    setBusy(true);
    try {
      setStatus(await refreshCalendar());
      load();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  const now = new Date();
  const noUrl = status !== null && !status.hasUrl;

  return (
    <div className="section-body calendar">
      <div className="cal-head">
        <div className="cal-tabs" role="tablist">
          <button role="tab" aria-selected={tab === "today"} onClick={() => setTab("today")}>
            오늘
          </button>
          <button role="tab" aria-selected={tab === "week"} onClick={() => setTab("week")}>
            이번 주
          </button>
        </div>
        {status && !noUrl && <span className="cal-updated">{updatedLabel(status)}</span>}
        <button
          className="cal-refresh"
          aria-label="새로고침"
          title="지금 일정 받기"
          disabled={busy || noUrl || status?.refreshing === true}
          onClick={refresh}
        >
          ↻
        </button>
      </div>
      {error && <p className="section-error">{error}</p>}
      {noUrl ? (
        <p className="section-empty">⚙ 설정에서 ICS 주소를 넣어 주세요</p>
      ) : (
        view &&
        (tab === "today" ? (
          <DayList day={view.today} emptyText="오늘 일정 없음" now={now} />
        ) : (
          <>
            {view.week.isNext && <p className="cal-next">다음 주</p>}
            {view.week.days.map((d) => (
              <section key={d.date} className={d.isPast ? "cal-day is-past" : "cal-day"}>
                <h4 className={d.isToday ? "cal-day-title is-today" : "cal-day-title"}>{dayTitle(d)}</h4>
                <DayList day={d} emptyText="일정 없음" now={now} />
              </section>
            ))}
          </>
        ))
      )}
    </div>
  );
}
