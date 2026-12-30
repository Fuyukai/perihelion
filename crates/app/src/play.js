/* Starts the game on a page. The files beside this one are its parts. */
import { decompress } from './fzstd.js';

/* Two pages would replace each other's saves. */
export const isOnly = () => new Promise(resolve => {
  if (!navigator.locks) return resolve(true);
  navigator.locks.request('perihelion', { ifAvailable: true }, lock => {
    resolve(!!lock);
    return lock && new Promise(() => {});
  });
});

/* The page only gives orders. The rest happens on other threads, which keep the sound going while the page is busy. */
const openSound = async (program, rom) => {
  const context = new AudioContext();
  if (!context.audioWorklet) throw new Error('the browser only allows it at 127.0.0.1, localhost, or with https');
  await context.audioWorklet.addModule(new URL('./speaker.js', import.meta.url));
  const speaker = new AudioWorkletNode(context, 'speaker', { numberOfInputs: 0, outputChannelCount: [2] });
  speaker.connect(context.destination);

  const mixer = new Worker(new URL('./mixer.js', import.meta.url), { type: 'module' }), { port1, port2 } = new MessageChannel();
  const opened = new Promise((resolve, reject) => {
    mixer.onmessage = ({ data: problem }) => problem ? reject(new Error(problem)) : resolve();
    mixer.onerror = event => reject(new Error(event.message ?? 'its thread does not start'));
  });
  mixer.postMessage({ program, rom, rate: context.sampleRate, speaker: port1 }, [rom, port1]);
  await opened;
  speaker.port.postMessage(port2, [port2]);

  return { context, send: order => mixer.postMessage(order) };
};

/* Browsers only allow sound after a click, and the game stands still while its page is hidden. */
const startSound = async sound => {
  try {
    const { context, send } = await sound;
    const follow = () => { document.hidden ? context.suspend() : context.resume() };
    document.addEventListener('visibilitychange', follow);
    follow();
    return send;
  } catch (problem) {
    return 'There is no sound: ' + (problem.message ?? problem);
  }
};

/* It is unpacked here, since browsers and web servers do not all know zstd. */
const loadProgram = async () => {
  const reply = await fetch(new URL('./player.wasm.zst', import.meta.url));
  if (!reply.ok) throw new Error(`player.wasm.zst cannot be loaded: ${reply.status}`);
  return WebAssembly.compile(decompress(new Uint8Array(await reply.arrayBuffer())));
};

/* Places for save states, as `STATE_COUNT` in `crates/window` has them. */
export const STATES = 9;

/* Loads the game from the contents of its ROM, its saves, and its save states, which can be empty. `settings` say in JSON how it starts, and `keep` gets a path
   and what is to be kept there. The ROM cannot be used afterwards. */
export const prepare = async ({ rom, card, more, states, settings, keep }) => {
  const [{ default: load, Player }, program] = await Promise.all([import('./player.js'), loadProgram()]);
  await load({ module_or_path: program });
  const player = new Player(rom, card, more, states, settings, keep);
  const sound = openSound(program, rom.buffer);
  sound.catch(() => {});

  /* Has to be called after a click. */
  const open = async canvas => player.open(canvas, await startSound(sound));
  return { player, open };
};
