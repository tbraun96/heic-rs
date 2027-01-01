// The "Live speed demo" dialog. Loaded on the button's first click, never before. It opens on the
// mountain bike ride (ride-session.mjs); the photo comparison (photo-session.mjs) is the second
// choice. One session runs at a time; changing the choice or closing the dialog ends it.
import { PhotoSession } from './photo-session.mjs';
import { RideSession } from './ride-session.mjs';

let session = null;

export function open(dialog, opener) {
  if (dialog.dataset.wired !== 'yes') wire(dialog, opener);
  dialog.showModal();
  begin(dialog);
}

function wire(dialog, opener) {
  dialog.dataset.wired = 'yes';
  dialog.querySelectorAll('[data-demo-close]').forEach((b) => b.addEventListener('click', () => dialog.close()));
  dialog.addEventListener('close', () => {
    session?.stop();
    session = null;
    opener.focus();
  });
  dialog.addEventListener('keydown', (e) => trapTab(dialog, e));
  dialog.querySelector('[data-demo-again]').addEventListener('click', () => session?.again());
  dialog.querySelector('[data-demo-toggle]').addEventListener('click', () => session?.toggle());
  dialog.querySelectorAll('input[name="demo-image"]').forEach((r) => r.addEventListener('change', () => begin(dialog)));
}

// Show the chosen comparison and start it.
function begin(dialog) {
  session?.stop();
  const kind = dialog.querySelector('input[name="demo-image"]:checked').dataset.kind;
  dialog.querySelectorAll('[data-for]').forEach((el) => { el.hidden = el.dataset.for !== kind; });
  dialog.setAttribute('aria-describedby', `speed-demo-how-${kind}`);
  dialog.querySelector('[data-demo-status]').textContent = '';
  session = kind === 'ride' ? new RideSession(dialog) : new PhotoSession(dialog);
  session.start();
}

// Tab and Shift+Tab cycle inside the dialog.
function trapTab(dialog, e) {
  if (e.key !== 'Tab') return;
  const focusable = [...dialog.querySelectorAll('button, input, a[href]')].filter((el) => !el.disabled && !el.closest('[hidden]'));
  const first = focusable[0];
  const last = focusable[focusable.length - 1];
  if (e.shiftKey && document.activeElement === first) { last.focus(); e.preventDefault(); }
  else if (!e.shiftKey && document.activeElement === last) { first.focus(); e.preventDefault(); }
}
