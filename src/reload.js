// B17. 화면에 보이는 탭만 짧은 요청으로 버전을 확인한다.
(() => {
  const { page, style: initial } = document.currentScript.dataset;
  let style = initial;
  const pause = () => new Promise(resolve => setTimeout(resolve, 600));
  function editing() {
    return [...document.querySelectorAll('form input:not([type=hidden]), form textarea')]
      .some(field => field.value !== field.defaultValue);
  }
  async function watch() {
    for (;;) {
      await pause();
      if (document.hidden) {
        await new Promise(resolve => document.addEventListener('visibilitychange', resolve, { once: true }));
      }
      try {
        const response = await fetch('/_reload?page=' + page + '&style=' + style, { cache: 'no-store', priority: 'low' });
        if (response.status === 204) continue;
        if (response.status === 404) return;
        if (!response.ok) throw new Error();
        const update = await response.text();
        if (update === 'page') {
          if (document.hidden || editing()) continue;
          location.reload();
          return;
        }
        const old = document.querySelector('link[rel="stylesheet"][href^="/style.css"]');
        if (old) {
          const fresh = old.cloneNode();
          fresh.href = '/style.css?v=' + encodeURIComponent(update);
          await new Promise((resolve, reject) => {
            fresh.onload = () => { old.remove(); resolve(); };
            fresh.onerror = () => { fresh.remove(); reject(); };
            old.after(fresh);
          });
        }
        style = update;
      } catch {
        await pause();
      }
    }
  }
  watch();
})();
