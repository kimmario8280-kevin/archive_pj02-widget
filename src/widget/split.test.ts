import { resizePair } from "./split";

const close = (got: [number, number], want: [number, number]) => {
  expect(got[0]).toBeCloseTo(want[0], 10);
  expect(got[1]).toBeCloseTo(want[1], 10);
};

test("경계를 옮긴 만큼 비율이 바뀐다", () => {
  close(resizePair([1, 1], 100, 1000, 160), [1.2, 0.8]);
});

test("오른쪽 칸은 최소 크기에서 멈춘다", () => {
  close(resizePair([1, 1], 900, 1000, 160), [1.68, 0.32]);
});

test("반대 방향도 대칭으로 멈춘다", () => {
  close(resizePair([1, 1], -100, 1000, 160), [0.8, 1.2]);
  close(resizePair([1, 1], -900, 1000, 160), [0.32, 1.68]);
});

test("두 칸 비율의 합은 유지된다", () => {
  for (const d of [-500, -37, 0, 12.5, 300, 1000]) {
    const [a, b] = resizePair([1.2, 1.2], d, 800, 80);
    expect(a + b).toBeCloseTo(2.4, 10);
  }
});

test("두 칸이 합쳐 최소 크기 두 배보다 좁으면 그대로 둔다", () => {
  expect(resizePair([1, 2], 50, 300, 160)).toEqual([1, 2]);
});
