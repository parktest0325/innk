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
