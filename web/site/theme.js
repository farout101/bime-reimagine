(() => {
  const key = 'burmify.theme';
  try {
    // The key's name before 0.2.0.
    const old = localStorage.getItem('bime.theme');
    if (old !== null) {
      if (localStorage.getItem(key) === null) localStorage.setItem(key, old);
      localStorage.removeItem('bime.theme');
    }
  } catch {}
  const root = document.documentElement;
  const meta = document.querySelector('meta[name="theme-color"]');

  let fading;
  function apply(theme, fade) {
    const mode = theme === 'dark' ? 'dark' : 'light';
    if (root.dataset.theme === mode) return;
    if (fade) {
      // Let colours fade for this one switch, then go back to snappy hovers.
      root.classList.add('theme-switching');
      clearTimeout(fading);
      const ms = parseFloat(getComputedStyle(root).getPropertyValue('--theme-duration')) || 0;
      fading = setTimeout(() => root.classList.remove('theme-switching'), ms + 100);
    }
    root.dataset.theme = mode;
    if (meta) meta.content = mode === 'light' ? '#f8f1e3' : '#101a3a';
    window.dispatchEvent(new Event('burmify-theme-change'));
  }

  let saved;
  try { saved = localStorage.getItem(key); } catch {}
  apply(saved);

  window.addEventListener('storage', event => {
    if (event.key === key || event.key === null) apply(event.newValue, true);
  });
  window.toggleBurmifyTheme = () => {
    const theme = root.dataset.theme === 'light' ? 'dark' : 'light';
    try { localStorage.setItem(key, theme); } catch {}
    apply(theme, true);
  };
})();
