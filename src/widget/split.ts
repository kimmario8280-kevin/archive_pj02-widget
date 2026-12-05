/**
 * 이웃한 두 칸(비율 a, b — 둘이 합쳐 pairPx 픽셀)의 경계를 deltaPx만큼 옮긴 새 비율.
 * 합 a+b는 유지하고, 어느 칸도 minPx보다 작아지지 않는다.
 * 두 칸이 합쳐 minPx의 두 배보다 좁으면 옮길 수 없으므로 원래 값을 그대로 돌려준다.
 */
export function resizePair(
  pair: [number, number],
  deltaPx: number,
  pairPx: number,
  minPx: number,
): [number, number] {
  if (pairPx < 2 * minPx) return pair;
  const sum = pair[0] + pair[1];
  const firstPx = (pair[0] / sum) * pairPx + deltaPx;
  const clamped = Math.min(Math.max(firstPx, minPx), pairPx - minPx);
  const first = (clamped / pairPx) * sum;
  return [first, sum - first];
}
