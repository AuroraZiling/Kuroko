// The way of the keyboard into a form that is not there yet: the first control that is made takes it.

let wanted = false;

/** The next control that is made takes the keyboard. */
export function focusNext(): void {
  wanted = true;
  requestAnimationFrame(() => {
    wanted = false;
  });
}

/** For a control, as it is made: gives it the keyboard when it is the one. */
export function focusing(): (control: { focus: () => void }) => void {
  const mine = wanted;
  wanted = false;
  return (control) => {
    if (mine) queueMicrotask(() => control.focus());
  };
}
