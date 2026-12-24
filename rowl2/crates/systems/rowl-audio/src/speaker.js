// Plays what the mixer of the game makes. The same file runs twice: in the page, and as the part of
// the browser that must never wait (an audio worklet).

/** Frames that are mixed at a time. */
const BLOCK = 512;
/** Seconds that are ready before they are heard: at first, and at most. */
const AHEAD = [0.06, 0.4];

if (globalThis.registerProcessor) {
  registerProcessor(
    "rowl-speaker",
    class extends AudioWorkletProcessor {
      blocks = [];
      /** How much of the first block was played. */
      at = 0;
      /** There was sound, so without more of it something is missing. */
      runs = false;
      gaps = 0;

      constructor() {
        super();
        this.port.onmessage = ({ data }) => this.blocks.push(data);
      }

      process(_, [[left, right]]) {
        for (let i = 0; i < left.length; i++) {
          const block = this.blocks[0];
          if (!block) {
            if (this.runs) this.gaps++;
            this.runs = false;
            break;
          }
          this.runs = true;
          left[i] = block[this.at++];
          right[i] = block[this.at++];
          if (this.at === block.length) {
            this.at = 0;
            this.blocks.shift();
            this.port.postMessage(this.gaps);
          }
        }
        return true;
      }
    },
  );
}

export class Speaker {
  constructor(fill, told) {
    this.fill = fill;
    this.told = told;
    this.context = new AudioContext({ latencyHint: "interactive" });
    this.rests = false;
    this.closed = false;
    /** Blocks that were handed over and not played yet. */
    this.waiting = 0;
    this.gaps = 0;
    this.ahead = AHEAD[0];
    // A browser allows no sound before the first touch or key, and a phone takes it away for a call.
    // Once it was allowed it stays so; only the first time has to be right at the touch, even when
    // there is nothing to hear yet.
    this.allowed = false;
    this.wake = () => {
      if (this.context.state === "running") this.allowed = true;
      else if (!this.rests || !this.allowed) this.resume();
    };
    for (const kind of ["pointerdown", "pointerup", "touchend", "keydown"]) {
      window.addEventListener(kind, this.wake, { capture: true, passive: true });
    }
    this.open().catch((error) => console.warn("no sound:", error));
  }

  get rate() {
    return this.context.sampleRate;
  }

  async resume() {
    try {
      await this.context.resume();
      this.allowed = true;
      if (this.rests) await this.context.suspend();
    } catch {
      // It was not allowed, or the game is over.
    }
  }

  async open() {
    const { context } = this;
    if (!context.audioWorklet) {
      this.open_old();
      return;
    }
    let node;
    try {
      await context.audioWorklet.addModule(import.meta.url);
      if (this.closed) return;
      node = new AudioWorkletNode(context, "rowl-speaker", {
        numberOfInputs: 0,
        outputChannelCount: [2],
      });
    } catch (error) {
      if (this.closed) return;
      console.warn("sound goes the old way:", error);
      this.open_old();
      return;
    }
    this.node = node;
    this.node.port.onmessage = ({ data: gaps }) => {
      this.waiting--;
      if (gaps !== this.gaps) {
        // The page was busy for longer than what was ready. That will happen again.
        this.gaps = gaps;
        this.ahead = Math.min(this.ahead * 1.5, AHEAD[1]);
      }
      this.feed();
    };
    this.node.connect(context.destination);
    this.feed();
  }

  /** A page without HTTPS, such as one from another computer in the house, has no worklets. */
  open_old() {
    this.node = this.context.createScriptProcessor(2048, 0, 2);
    this.ahead = (2 * 2048) / this.rate;
    this.node.onaudioprocess = ({ outputBuffer }) => {
      const sound = this.fill(outputBuffer.length);
      const [left, right] = [outputBuffer.getChannelData(0), outputBuffer.getChannelData(1)];
      for (let i = 0; i < left.length; i++) {
        left[i] = sound[2 * i];
        right[i] = sound[2 * i + 1];
      }
      this.tell();
    };
    this.node.connect(this.context.destination);
  }

  feed() {
    while (this.waiting * BLOCK < this.ahead * this.rate) {
      const block = this.fill(BLOCK);
      this.node.port.postMessage(block, [block.buffer]);
      this.waiting++;
    }
    this.tell();
  }

  tell() {
    const { baseLatency = 0, outputLatency = 0 } = this.context;
    this.told(this.ahead + (outputLatency || baseLatency), this.gaps);
  }

  rest(rest) {
    this.rests = rest;
    if (rest) this.context.suspend().catch(() => {});
    else this.resume();
  }

  close() {
    this.closed = true;
    for (const kind of ["pointerdown", "pointerup", "touchend", "keydown"]) {
      window.removeEventListener(kind, this.wake, { capture: true });
    }
    if (this.node?.port) this.node.port.onmessage = null;
    if (this.node) this.node.onaudioprocess = null;
    this.node?.disconnect();
    this.context.close().catch(() => {});
  }
}
