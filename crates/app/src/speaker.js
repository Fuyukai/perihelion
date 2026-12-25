/* Plays what the mixer sends, on the browser's own thread for sound. */
const READY = sampleRate / 25, BLOCK = 512;

registerProcessor('speaker', class extends AudioWorkletProcessor {
  constructor() {
    super();
    this.blocks = [];
    this.place = 0;
    /* Samples that are ready or on their way. */
    this.due = 0;

    this.port.onmessage = ({ data: mixer }) => {
      this.mixer = mixer;
      mixer.onmessage = ({ data: block }) => this.blocks.push(block);
    };
  }

  process(_, [[left, right]]) {
    if (!this.mixer) return true;

    for (let at = 0; at < left.length && this.blocks.length; at++) {
      const block = this.blocks[0];
      left[at] = block[this.place++];
      right[at] = block[this.place++];
      this.due--;
      if (this.place === block.length) { this.blocks.shift(); this.place = 0 }
    }

    for (; this.due < READY; this.due += BLOCK) this.mixer.postMessage(BLOCK);
    return true;
  }
});
