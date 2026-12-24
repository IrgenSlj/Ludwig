// The zoom key assigns a drag to one axis; `send` takes it to the view last touched, a drawing's in the Rust session.
export function bindZoom(button, { tap, close, fit, send, gap }) {
  let drag = null;
  let lastTap = -Infinity;
  button.addEventListener('pointerdown', (e) => {
    if (e.button !== 0 || drag) return;
    button.setPointerCapture(e.pointerId);
    drag = { id: e.pointerId, x: e.clientX, y: e.clientY, axis: null };
  });
  window.addEventListener('pointermove', (e) => {
    if (e.pointerId !== drag?.id) return;
    e.stopPropagation();
    const dx = e.clientX - drag.x, dy = e.clientY - drag.y;
    if (!drag.axis) {
      if (Math.max(Math.abs(dx), Math.abs(dy)) < 6) return;
      drag.axis = Math.abs(dx) > Math.abs(dy) ? 'x' : 'y';
      close();
      lastTap = -Infinity;
    }
    drag.x = e.clientX;
    drag.y = e.clientY;
    if (drag.axis === 'x') send({ do: 'pan_view', dx, dy: 0 });
    else send({ do: 'zoom', k: Math.exp(-dy / 160) });
  }, true);
  window.addEventListener('pointerup', (e) => {
    if (e.pointerId !== drag?.id) return;
    e.stopPropagation();
    const { axis } = drag;
    drag = null;
    if (axis) return;
    if (e.timeStamp - lastTap <= gap()) {
      lastTap = -Infinity;
      close();
      fit();
    } else {
      lastTap = e.timeStamp;
      tap(false);
    }
  }, true);
  const cancel = (e) => {
    if (e.pointerId === drag?.id) drag = null;
  };
  window.addEventListener('pointercancel', cancel, true);
  window.addEventListener('blur', () => {
    drag = null;
    lastTap = -Infinity;
  });
  button.addEventListener('click', (e) => {
    if (e.detail === 0) tap(true);
  });
  button.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowRight' || e.key === 'ArrowDown') {
      e.preventDefault();
      tap(true);
    }
  });
}
