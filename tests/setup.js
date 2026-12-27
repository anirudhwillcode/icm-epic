// jsdom gaps: <dialog> modal API and scrollIntoView.
if (typeof HTMLDialogElement !== 'undefined' && !HTMLDialogElement.prototype.showModal) {
  HTMLDialogElement.prototype.showModal = function showModal() { this.open = true; };
  HTMLDialogElement.prototype.close = function close(rv) {
    if (!this.open) return;
    if (rv !== undefined) this.returnValue = rv;
    this.open = false;
    this.dispatchEvent(new Event('close'));
  };
}
if (!Element.prototype.scrollIntoView) Element.prototype.scrollIntoView = function scrollIntoView() {};
