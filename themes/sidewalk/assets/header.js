// B102. Keep search usable as a plain GET form when scripting is unavailable.
const search = document.querySelector('.find');
search.addEventListener('toggle', () => {
  if (search.open) search.querySelector('input').focus({preventScroll: true});
});
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && search.open) {
    search.open = false;
    search.querySelector('summary').focus();
  }
});
document.addEventListener('pointerdown', (e) => {
  if (search.open && !search.contains(e.target)) search.open = false;
});
document.addEventListener('focusin', (e) => {
  if (search.open && !search.contains(e.target)) search.open = false;
});

// B165. Large animated covers stay off the network until the card is on screen.
function showCover(cover) {
  const image = new Image();
  image.alt = '';
  image.decoding = 'async';
  image.fetchPriority = 'low';
  image.onload = () => cover.replaceChildren(image);
  image.onerror = () => cover.removeAttribute('data-cover');
  image.src = cover.dataset.cover;
}
const covers = document.querySelectorAll('.project-cover[data-cover]');
if (covers.length && 'IntersectionObserver' in window) {
  const observer = new IntersectionObserver(entries => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      observer.unobserve(entry.target);
      showCover(entry.target);
    }
  });
  covers.forEach(cover => observer.observe(cover));
} else {
  covers.forEach(showCover);
}
