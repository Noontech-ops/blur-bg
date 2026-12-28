import init, { blur_background } from './pkg/blur_bg.js';

let wasmReady = false;
let originalBytes = null;
let resultBlobUrl = null;

const uploadZone = document.getElementById('uploadZone');
const uploadContent = document.getElementById('uploadContent');
const fileInput = document.getElementById('fileInput');
const controls = document.getElementById('controls');
const blurSlider = document.getElementById('blurSlider');
const sensSlider = document.getElementById('sensSlider');
const blurVal = document.getElementById('blurVal');
const sensVal = document.getElementById('sensVal');
const processBtn = document.getElementById('processBtn');
const status = document.getElementById('status');
const statusText = document.getElementById('statusText');
const comparison = document.getElementById('comparison');
const beforeImg = document.getElementById('beforeImg');
const afterImg = document.getElementById('afterImg');
const compareOverlay = document.getElementById('compareOverlay');
const compareSlider = document.getElementById('compareSlider');
const compareWrapper = document.getElementById('compareWrapper');
const actions = document.getElementById('actions');
const downloadBtn = document.getElementById('downloadBtn');
const resetBtn = document.getElementById('resetBtn');

async function initWasm() {
  try {
    await init();
    wasmReady = true;
  } catch (e) {
    console.error('WASM init failed:', e);
  }
}

initWasm();

uploadZone.addEventListener('click', () => fileInput.click());
uploadZone.addEventListener('dragover', e => { e.preventDefault(); uploadZone.classList.add('drag-over'); });
uploadZone.addEventListener('dragleave', () => uploadZone.classList.remove('drag-over'));
uploadZone.addEventListener('drop', e => {
  e.preventDefault();
  uploadZone.classList.remove('drag-over');
  const file = e.dataTransfer.files[0];
  if (file && file.type.startsWith('image/')) loadFile(file);
});
fileInput.addEventListener('change', () => {
  if (fileInput.files[0]) loadFile(fileInput.files[0]);
});

blurSlider.addEventListener('input', () => { blurVal.textContent = blurSlider.value; });
sensSlider.addEventListener('input', () => { sensVal.textContent = (sensSlider.value / 100).toFixed(2); });

processBtn.addEventListener('click', process);
downloadBtn.addEventListener('click', download);
resetBtn.addEventListener('click', reset);

function loadFile(file) {
  const reader = new FileReader();
  reader.onload = () => {
    originalBytes = new Uint8Array(reader.result);
    const blob = new Blob([originalBytes], { type: file.type });
    beforeImg.src = URL.createObjectURL(blob);
    uploadZone.style.display = 'none';
    controls.style.display = 'flex';
    comparison.style.display = 'none';
    actions.style.display = 'none';
  };
  reader.readAsArrayBuffer(file);
}

async function process() {
  if (!wasmReady || !originalBytes) return;
  processBtn.disabled = true;
  status.style.display = 'flex';
  statusText.textContent = 'Detecting subject and applying blur...';

  await new Promise(r => setTimeout(r, 50));

  try {
    const radius = parseInt(blurSlider.value);
    const sensitivity = parseInt(sensSlider.value) / 100;
    const result = blur_background(originalBytes, radius, sensitivity);
    const pngData = result.png_data;

    if (resultBlobUrl) URL.revokeObjectURL(resultBlobUrl);
    const blob = new Blob([pngData], { type: 'image/png' });
    resultBlobUrl = URL.createObjectURL(blob);
    afterImg.src = resultBlobUrl;

    afterImg.onload = () => {
      comparison.style.display = 'block';
      actions.style.display = 'flex';
      status.style.display = 'none';
      processBtn.disabled = false;
      setSliderPosition(0.5);
      setupCompareSlider();
    };
  } catch (e) {
    statusText.textContent = 'Error: ' + e;
    processBtn.disabled = false;
  }
}

function setSliderPosition(ratio) {
  const pct = (ratio * 100).toFixed(2) + '%';
  compareOverlay.style.width = pct;
  compareSlider.style.left = pct;
}

function setupCompareSlider() {
  let dragging = false;

  const getPos = (e) => {
    const rect = compareWrapper.getBoundingClientRect();
    const clientX = e.touches ? e.touches[0].clientX : e.clientX;
    return Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
  };

  const onMove = (e) => {
    if (!dragging) return;
    e.preventDefault();
    setSliderPosition(getPos(e));
  };

  const onUp = () => { dragging = false; };

  compareWrapper.addEventListener('mousedown', (e) => { dragging = true; setSliderPosition(getPos(e)); });
  compareWrapper.addEventListener('touchstart', (e) => { dragging = true; setSliderPosition(getPos(e)); }, { passive: true });
  window.addEventListener('mousemove', onMove);
  window.addEventListener('touchmove', onMove, { passive: false });
  window.addEventListener('mouseup', onUp);
  window.addEventListener('touchend', onUp);
}

function download() {
  if (!resultBlobUrl) return;
  const a = document.createElement('a');
  a.href = resultBlobUrl;
  a.download = 'blur-bg-result.png';
  a.click();
}

function reset() {
  originalBytes = null;
  if (resultBlobUrl) { URL.revokeObjectURL(resultBlobUrl); resultBlobUrl = null; }
  uploadZone.style.display = 'block';
  controls.style.display = 'none';
  comparison.style.display = 'none';
  actions.style.display = 'none';
  fileInput.value = '';
}
