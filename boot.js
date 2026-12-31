// Use the hashed, preloaded bindings without Trunk's default inline script.
const entry = document.querySelector('link[rel="modulepreload"]');
try {
  if (!entry) throw new Error('Missing WASM bindings');
  const { default: init } = await import(entry.href);
  const wasm = document.querySelector('link[rel="preload"][type="application/wasm"]');
  if (!wasm) throw new Error('Missing WASM binary');
  await init({ module_or_path: wasm.href });
} catch (error) {
  document.querySelector('#reason').textContent = '계산기를 시작하지 못했어요. 페이지를 새로 열어 주세요.';
  console.error(error);
}
