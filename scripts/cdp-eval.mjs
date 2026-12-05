// 사용: node scripts/cdp-eval.mjs "<JS 식>" — WebView2 페이지(디버깅 포트 9223)에서 식을 평가(await 지원)하고 결과를 출력.
// 앱을 WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9223 로 실행했을 때만 동작한다.
const targets = await (await fetch("http://127.0.0.1:9223/json")).json();
const page = targets.find((t) => t.type === "page");
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((r) => (ws.onopen = r));
ws.onmessage = (m) => {
  const msg = JSON.parse(m.data);
  if (msg.id !== 1) return;
  const r = msg.result?.result;
  console.log(msg.result?.exceptionDetails ? "EXC " + JSON.stringify(msg.result.exceptionDetails.exception?.description) : JSON.stringify(r?.value ?? r));
  ws.close();
};
ws.send(JSON.stringify({ id: 1, method: "Runtime.evaluate", params: { expression: `(async () => (${process.argv[2]}))()`, awaitPromise: true, returnByValue: true } }));
