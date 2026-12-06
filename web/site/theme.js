(() => {
  const key = 'bime.theme';
  const root = document.documentElement;
  const meta = document.querySelector('meta[name="theme-color"]');

  function apply(theme) {
    const mode = theme === 'light' ? 'light' : 'dark';
    if (root.dataset.theme === mode) return;
    root.dataset.theme = mode;
    if (meta) meta.content = mode === 'light' ? '#f8f1e3' : '#101a3a';
    window.dispatchEvent(new Event('bime-theme-change'));
  }

  let saved;
  try { saved = localStorage.getItem(key); } catch {}
  apply(saved);

  window.addEventListener('storage', event => {
    if (event.key === key || event.key === null) apply(event.newValue);
  });
  window.toggleBimeTheme = () => {
    const theme = root.dataset.theme === 'light' ? 'dark' : 'light';
    try { localStorage.setItem(key, theme); } catch {}
    apply(theme);
  };
})();
