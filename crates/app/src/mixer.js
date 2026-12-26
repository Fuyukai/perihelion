/* Mixes the sound of the game on a thread of its own, so that a busy page does not interrupt it. */
import load, { Sound } from './player.js';

let opened = null;

async function open({ program, rom, rate, speaker }) {
  await load({ module_or_path: program });
  const sound = new Sound(new Uint8Array(rom), rate);

  speaker.onmessage = ({ data: count }) => {
    const samples = sound.play(count);
    speaker.postMessage(samples, [samples.buffer]);
  };
  return sound;
}

/* The first message has what is needed to start. The others are orders. */
onmessage = ({ data }) => {
  if (opened) { opened.then(sound => sound.obey(data)); return }
  opened = open(data);
  opened.then(() => postMessage(null), problem => postMessage(String(problem.message ?? problem)));
};
