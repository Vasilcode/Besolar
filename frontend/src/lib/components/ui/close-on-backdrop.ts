export function closeOnBackdrop(dialog: HTMLDialogElement) {
 let pressedBackdrop = false;

 function isBackdrop(event: MouseEvent) {
  if (event.target !== dialog) return false;
  const { left, right, top, bottom } = dialog.getBoundingClientRect();
  return event.clientX < left || event.clientX >= right || event.clientY < top || event.clientY >= bottom;
 }

 function pointerDown(event: PointerEvent) {
  pressedBackdrop = event.isPrimary && event.button === 0 && isBackdrop(event);
 }

 function cancelPress() {
  pressedBackdrop = false;
 }

 function click(event: MouseEvent) {
  const shouldClose = pressedBackdrop && isBackdrop(event);
  cancelPress();
  if (shouldClose && dialog.open) dialog.close();
 }

 dialog.addEventListener('pointerdown', pointerDown);
 dialog.addEventListener('pointercancel', cancelPress);
 dialog.addEventListener('click', click);

 return {
  destroy() {
   dialog.removeEventListener('pointerdown', pointerDown);
   dialog.removeEventListener('pointercancel', cancelPress);
   dialog.removeEventListener('click', click);
  }
 };
}
