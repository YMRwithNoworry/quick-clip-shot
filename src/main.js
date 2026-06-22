const MIN_SELECTION_SIZE = 2;

const tauriApi = window.__TAURI__;
const invoke = tauriApi?.core?.invoke ?? (async () => {
  throw new Error('未检测到 Tauri API，请通过 npm run dev 或 Tauri 可执行文件启动。');
});
const listen = tauriApi?.event?.listen ?? (async () => undefined);

const overlay = document.querySelector('#capture-overlay');
const selection = document.querySelector('#selection');
const selectionSize = document.querySelector('#selection-size');
const statusText = document.querySelector('#status');
const startButton = document.querySelector('#start-capture');
const confirmButton = document.querySelector('#confirm-capture');
const cancelButton = document.querySelector('#cancel-capture');

let isCapturing = false;
let isDragging = false;
let virtualScreen = { x: 0, y: 0, width: window.innerWidth, height: window.innerHeight };
let dragStart = null;
let currentSelection = null;

function setStatus(message) {
  statusText.textContent = message;
}

function normalizeSelection(start, end) {
  const x = Math.round(Math.min(start.x, end.x));
  const y = Math.round(Math.min(start.y, end.y));
  const width = Math.round(Math.abs(end.x - start.x));
  const height = Math.round(Math.abs(end.y - start.y));

  return { x, y, width, height };
}

function isValidSelection(region) {
  return region.width >= MIN_SELECTION_SIZE && region.height >= MIN_SELECTION_SIZE;
}

function toScreenRegion(region) {
  const scaleFactor = window.devicePixelRatio || 1;

  return {
    x: virtualScreen.x + Math.round(region.x * scaleFactor),
    y: virtualScreen.y + Math.round(region.y * scaleFactor),
    width: Math.round(region.width * scaleFactor),
    height: Math.round(region.height * scaleFactor),
  };
}

function drawSelection(region) {
  if (!isValidSelection(region)) {
    selection.classList.add('hidden');
    selectionSize.textContent = '';
    confirmButton.disabled = true;
    return;
  }

  selection.style.left = `${region.x}px`;
  selection.style.top = `${region.y}px`;
  selection.style.width = `${region.width}px`;
  selection.style.height = `${region.height}px`;
  selectionSize.textContent = `${region.width} × ${region.height}`;
  selection.classList.remove('hidden');
  confirmButton.disabled = false;
}

async function beginCapture() {
  if (isCapturing) {
    return;
  }

  try {
    isCapturing = true;
    setStatus('正在进入截屏模式…');
    virtualScreen = await invoke('prepare_capture_window');
    currentSelection = null;
    dragStart = null;
    confirmButton.disabled = true;
    selection.classList.add('hidden');
    document.body.classList.add('capturing');
    overlay.classList.remove('hidden');
    overlay.setAttribute('aria-hidden', 'false');
    setStatus('拖拽选择截图区域，Enter 确认，Esc 取消。');
  } catch (error) {
    isCapturing = false;
    setStatus(`进入截屏模式失败：${error}`);
    await invoke('restore_main_window').catch(() => undefined);
  }
}

async function finishCapture() {
  if (!isCapturing || !currentSelection || !isValidSelection(currentSelection)) {
    return;
  }

  const region = toScreenRegion(currentSelection);
  try {
    confirmButton.disabled = true;
    setStatus('正在复制截图到剪切板…');
    overlay.classList.add('hidden');
    overlay.setAttribute('aria-hidden', 'true');
    await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
    await invoke('copy_region_to_clipboard', { region });
    setStatus('截图已复制到剪切板。');
  } catch (error) {
    setStatus(`截图失败：${error}`);
  } finally {
    isCapturing = false;
    isDragging = false;
    document.body.classList.remove('capturing');
    selection.classList.add('hidden');
    await invoke('restore_main_window').catch(() => undefined);
  }
}

async function cancelCapture() {
  if (!isCapturing) {
    return;
  }

  isCapturing = false;
  isDragging = false;
  currentSelection = null;
  overlay.classList.add('hidden');
  overlay.setAttribute('aria-hidden', 'true');
  document.body.classList.remove('capturing');
  selection.classList.add('hidden');
  confirmButton.disabled = true;
  setStatus('已取消截屏。');
  await invoke('restore_main_window').catch(() => undefined);
}

startButton.addEventListener('click', beginCapture);
confirmButton.addEventListener('click', finishCapture);
cancelButton.addEventListener('click', cancelCapture);

window.addEventListener('keydown', (event) => {
  if (!isCapturing) {
    return;
  }

  if (event.key === 'Escape') {
    event.preventDefault();
    void cancelCapture();
  }

  if (event.key === 'Enter') {
    event.preventDefault();
    void finishCapture();
  }
});

overlay.addEventListener('pointerdown', (event) => {
  if (event.button !== 0) {
    return;
  }

  overlay.setPointerCapture(event.pointerId);
  isDragging = true;
  dragStart = { x: event.clientX, y: event.clientY };
  currentSelection = normalizeSelection(dragStart, dragStart);
  drawSelection(currentSelection);
});

overlay.addEventListener('pointermove', (event) => {
  if (!isDragging || !dragStart) {
    return;
  }

  currentSelection = normalizeSelection(dragStart, { x: event.clientX, y: event.clientY });
  drawSelection(currentSelection);
});

overlay.addEventListener('pointerup', (event) => {
  if (!isDragging) {
    return;
  }

  isDragging = false;
  overlay.releasePointerCapture(event.pointerId);
});

void listen('shortcut-capture', beginCapture);

window.addEventListener('resize', () => {
  if (!isCapturing) {
    return;
  }
  virtualScreen.width = window.innerWidth;
  virtualScreen.height = window.innerHeight;
});

if (!window.__TAURI__) {
  setStatus('未检测到 Tauri API，请通过 npm run dev 或 Tauri 可执行文件启动。');
}
