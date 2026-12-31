// The small line beside the pointer: how far and at what angle, or two sides, and what is typed. The pad says it
// (`pad/values.rs`); here it follows a mouse or a pen over the drawing.

/** How far right of the pointer and under it, px: clear of the sign of a snap and of the cross. */
const [RIGHT, UNDER] = [18, 20];

export class AtPointer {
  constructor(pad) {
    this.pad = pad;
    this.el = document.createElement('output');
    Object.assign(this.el, { id: 'at-pointer', hidden: true, ariaHidden: 'true' });
    document.body.append(this.el);
    this.over = false;
    addEventListener('pointermove', ({ clientX: x, clientY: y, pointerType, target }) => {
      this.over = pointerType !== 'touch' && target.localName === 'canvas';
      this.at = [x, y];
      if (!this.el.hidden) this.place();
    }, { capture: true, passive: true });
  }

  /** After a step of the pad. */
  show() {
    const text = this.over ? this.pad.values() : '';
    if (text !== this.el.textContent) this.el.textContent = text;
    this.el.hidden = !text;
    if (text) this.place();
  }

  /** Where the window ends it goes to the other side of the pointer. */
  place() {
    if (!this.over) return void (this.el.hidden = true);
    const [x, y] = this.at;
    const { offsetWidth: w, offsetHeight: h } = this.el;
    const left = x + RIGHT + w > innerWidth ? x - RIGHT - w : x + RIGHT;
    const top = y + UNDER + h > innerHeight ? y - UNDER - h : y + UNDER;
    this.el.style.transform = `translate(${left}px,${top}px)`;
  }
}
