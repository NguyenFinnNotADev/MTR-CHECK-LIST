// The game's own button click (ui.button.click), taken from the icons folder like the other Minecraft assets.
import { assetBase } from '../platform';
import { useStore } from '../store';

const VOLUME = 0.25; // what the game uses for its buttons
const BUTTONS = 'button, select, input[type=checkbox], input[type=range], label:has(> input[type=checkbox])';
const AREAS = '.row[data-key], .ghead'; // clickable, but a click inside an open panel is not one
let ctx: AudioContext | null = null;
let sound: Promise<AudioBuffer> | null = null;

async function play() {
  const { settings } = useStore.getState();
  if (!settings.mcSound || !settings.theme.startsWith('mc')) return;
  try {
    ctx ??= new AudioContext();
    const c = ctx;
    sound ??= fetch(`${assetBase}icons/ui/mc/click.ogg`).then(r => r.arrayBuffer()).then(b => c.decodeAudioData(b));
    const src = c.createBufferSource(), gain = c.createGain();
    src.buffer = await sound;
    gain.gain.value = VOLUME;
    src.connect(gain).connect(c.destination);
    src.start();
  } catch { sound = null; /* no sound file or audio device: stay silent */ }
}

const clickable = (t: EventTarget | null) => {
  const el = t as Element | null;
  return !!el?.closest?.(BUTTONS) || (!!el?.closest?.(AREAS) && !el.closest('.cpanel, input'));
};

let installed = false;
export function installClickSound() {
  if (installed) return;
  installed = true;
  let mouseAt = -1000;
  // like the game, sound on press rather than release
  window.addEventListener('pointerdown', e => { mouseAt = Infinity; if (e.button === 0 && clickable(e.target)) void play(); }, true);
  window.addEventListener('pointerup', () => { mouseAt = performance.now(); }, true);
  // keyboard "clicks" have no pointer press before them
  window.addEventListener('click', e => { if (e.detail === 0 && performance.now() - mouseAt > 150 && clickable(e.target)) void play(); }, true);
}
