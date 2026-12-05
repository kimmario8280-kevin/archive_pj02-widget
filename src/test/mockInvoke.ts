import { invoke } from "@tauri-apps/api/core";
import { vi } from "vitest";

/**
 * `vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }))`를 한 테스트 파일에서
 * 명령 이름 → 응답 값으로 설정한다.
 * - 값이 `Error`면 Tauri처럼 메시지 **문자열**로 reject
 * - map에 없는 명령은 `"unmocked: <cmd>"`로 reject (빠뜨린 명령을 바로 알 수 있게)
 * 이전 테스트의 호출 기록은 지운다.
 */
export function mockInvoke(map: Record<string, unknown>) {
  const mocked = vi.mocked(invoke);
  mocked.mockReset();
  mocked.mockImplementation((cmd: string) => {
    if (!(cmd in map)) return Promise.reject(`unmocked: ${cmd}`);
    const v = map[cmd];
    return v instanceof Error ? Promise.reject(v.message) : Promise.resolve(v);
  });
}
