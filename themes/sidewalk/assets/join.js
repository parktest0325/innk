// B149. Loading the home page must never load the game graph or start a socket.
const entry = document.querySelector('#town-entry');
const button = document.querySelector('#town-join');
const label = button.querySelector('span');
const status = document.querySelector('#join-status');
const layout = document.querySelector('#town-layout');
let attempt = 0;
let town;
let styles;

function lobby(message = '') {
  attempt++;
  if (town) town.hidden = true;
  entry.hidden = false;
  button.disabled = false;
  label.textContent = '서버 접속';
  status.textContent = message;
}

function mount() {
  const fragment = layout.content.cloneNode(true);
  town = fragment.querySelector('#town');
  const links = [...fragment.querySelectorAll('link')];
  const ready = Promise.all(links.map(link => new Promise((resolve, reject) => {
    link.onload = resolve;
    link.onerror = reject;
  })));
  layout.before(fragment);
  return ready.catch(error => {
    links.forEach(link => link.remove());
    town.remove();
    town = styles = undefined;
    throw error;
  });
}

button.hidden = false;
button.addEventListener('click', async () => {
  if (button.disabled || entry.hidden) return;
  const current = ++attempt;
  button.disabled = true;
  label.textContent = '접속 중…';
  status.textContent = '';
  try {
    styles ??= mount();
    await styles;
    if (current !== attempt) return;
    const { enter } = await import('./town.js');
    if (current !== attempt) return;
    enter(() => {
      if (current !== attempt) return;
      entry.hidden = true;
      town.hidden = false;
      town.querySelector('#streets').focus({preventScroll: true});
    }, message => {
      if (current === attempt) lobby(message);
    });
  } catch {
    if (current === attempt) lobby('게임을 불러오지 못했어요. 새로고침 후 다시 시도해 주세요.');
  }
});

// Invalidate even a pending dynamic import. Back/forward restores the lobby.
window.addEventListener('pagehide', () => lobby());
window.addEventListener('pageshow', event => {
  if (event.persisted) lobby();
});
