/* Runs the game with the files of the computer that serves the page. */
import { isOnly, prepare } from './play.js';

const get = async path => {
  const reply = await fetch(path);
  if (!reply.ok) throw new Error(await reply.text());
  return reply;
};
const bytes = async path => new Uint8Array(await (await get(path)).arrayBuffer());

const keep = async (path, body) => {
  const kind = typeof body === 'string' ? 'application/json' : 'application/octet-stream';
  const reply = await fetch(path, { method: 'PUT', headers: { 'Content-Type': kind }, body }).catch(() => null);
  if (!reply) throw new Error('server died...?');
  const answer = await reply.text();
  if (!reply.ok) throw new Error(answer);
  return answer;
};

/* Each state comes after its length. */
const split = contents => {
  const view = new DataView(contents.buffer), states = [];
  for (let at = 0; at < contents.length;) {
    const start = at + 4;
    at = start + view.getUint32(at, true);
    states.push(contents.slice(start, at));
  }
  return states;
};

const load = async () => {
  if (!await isOnly()) throw new Error('The game is already open in another tab');
  const [rom, card, more, settings] = await Promise.all([
    bytes('/rom'), bytes('/save'), bytes('/save/more'), get('/start').then(reply => reply.text()),
  ]);
  const states = split(await bytes('/states'));
  return prepare({ rom, card, more, states, settings, keep });
};

/* Loads the game, and shows it in the canvas once the button on its cover is clicked. The cover has a text before the button.
   Returns the game as soon as it is loaded. */
export const host = async (canvas, cover) => {
  const start = cover.querySelector('button');
  const say = text => { cover.firstChild.textContent = text; cover.hidden = false; start.hidden = true };

  let game;
  try { game = await load() } catch (problem) { say(problem.message ?? problem); throw problem }

  say('');
  start.hidden = false;
  start.onclick = async () => {
    say('');
    cover.hidden = true;
    canvas.focus();
    try { await game.open(canvas) } catch (problem) { say('The game cannot be shown: ' + (problem.message ?? problem)) }
  };
  setInterval(() => {
    const failure = game.player.failure();
    if (failure) say('The game has failed: ' + failure);
  }, 1000);

  return game.player;
};
