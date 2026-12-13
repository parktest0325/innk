// B32. 줄바꿈과 들여쓰기를 포함한 코드만 복사한다.
for (const code of document.querySelectorAll('.body pre > code')) {
  const pre = code.parentElement;
  const frame = document.createElement('div');
  frame.className = 'code-block';
  const bar = document.createElement('div');
  bar.className = 'code-bar';
  const language = [...code.classList].find(name => name.startsWith('language-'));
  bar.textContent = language?.slice(9) || 'Code';
  const button = document.createElement('button');
  button.type = 'button';
  button.textContent = '복사';
  button.setAttribute('aria-live', 'polite');
  let reset;
  button.addEventListener('click', async () => {
    clearTimeout(reset);
    try {
      await navigator.clipboard.writeText(code.textContent);
      button.textContent = '복사됨';
    } catch {
      const range = document.createRange();
      range.selectNodeContents(code);
      const selection = window.getSelection();
      selection.removeAllRanges();
      selection.addRange(range);
      button.textContent = '선택한 코드를 복사하세요';
    }
    reset = setTimeout(() => { button.textContent = '복사'; }, 2500);
  });
  pre.before(frame);
  bar.append(button);
  frame.append(bar, pre);
}

// B39. CSS에서 길이 속성을 읽지 못하는 브라우저에도 같은 크기를 적용한다.
if (!CSS.supports('width', 'attr(data-width type(<length-percentage>))')) {
  for (const image of document.querySelectorAll('.body img[data-width], .body img[data-max-width]')) {
    if (image.dataset.width) image.style.width = image.dataset.width;
    if (image.dataset.maxWidth) image.style.maxWidth = `min(100%, ${image.dataset.maxWidth})`;
  }
}

// B33. 본문에 이미 표시된 이미지만 사용하고 링크가 걸린 이미지는 원래 동작을 유지한다.
const images = document.querySelectorAll('.body img:not(a img)');
if (images.length) {
  const viewer = document.createElement('dialog');
  viewer.className = 'image-viewer';
  viewer.setAttribute('aria-label', '이미지 확대');
  const full = document.createElement('img');
  const close = document.createElement('button');
  close.type = 'button';
  close.textContent = '닫기 ×';
  viewer.append(close, full);
  document.body.append(viewer);
  viewer.addEventListener('click', () => viewer.close());
  viewer.addEventListener('close', () => full.removeAttribute('src'));
  for (const image of images) {
    const open = () => {
      full.src = image.currentSrc || image.src;
      full.alt = image.alt;
      viewer.showModal();
    };
    image.tabIndex = 0;
    image.setAttribute('role', 'button');
    image.setAttribute('aria-haspopup', 'dialog');
    image.setAttribute('aria-label', (image.alt || '이미지') + ' 확대');
    image.addEventListener('click', open);
    image.addEventListener('keydown', event => {
      if (event.key === 'Enter' || event.key === ' ') {
        event.preventDefault();
        open();
      }
    });
  }
}
