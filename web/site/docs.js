// Highlight the section being read and provide a floating contents menu on phones.
(() => {
  const contents = document.querySelector('.story-contents');
  if (!contents) return;
  const links = [...contents.querySelectorAll('a[href^="#"]')];
  const sections = links.map((link) => document.getElementById(link.hash.slice(1))).filter(Boolean);
  if (!sections.length) return;

  const floating = document.createElement('div');
  floating.className = 'contents-control';
  const toggle = document.createElement('button');
  toggle.className = 'contents-toggle';
  toggle.type = 'button';
  toggle.textContent = 'On this page';
  contents.id = 'page-contents';
  toggle.setAttribute('aria-controls', contents.id);
  toggle.setAttribute('aria-expanded', 'false');
  contents.before(floating);
  floating.append(toggle, contents);

  const open = () => toggle.getAttribute('aria-expanded') === 'true';
  function showActiveLink() {
    const link = contents.querySelector('.active');
    if (!link || !contents.clientHeight) return;
    const box = contents.getBoundingClientRect();
    const r = link.getBoundingClientRect();
    if (r.top < box.top || r.bottom > box.bottom) {
      contents.scrollTop += r.top - box.top - (box.height - r.height) / 2;
    }
  }
  function setOpen(expanded) {
    toggle.setAttribute('aria-expanded', String(expanded));
    if (expanded) showActiveLink();
  }
  toggle.addEventListener('click', () => setOpen(!open()));
  document.addEventListener('click', (event) => {
    if (open() && !floating.contains(event.target)) setOpen(false);
  });
  document.addEventListener('keydown', (event) => {
    if (event.key === 'Escape' && open() && toggle.offsetWidth) {
      setOpen(false);
      toggle.focus();
    }
  });
  contents.addEventListener('click', (event) => {
    const link = event.target.closest('a');
    if (!link || !open() || !toggle.offsetWidth) return;
    const section = document.getElementById(link.hash.slice(1));
    if (section) {
      section.tabIndex = -1;
      section.focus({ preventScroll: true });
    }
    setOpen(false);
  });

  let current = null;
  function update() {
    const line = innerHeight * 0.3;
    let active = sections[0];
    for (const section of sections) {
      if (section.getBoundingClientRect().top <= line) active = section;
    }
    if (innerHeight + scrollY >= document.documentElement.scrollHeight - 4) active = sections[sections.length - 1];
    if (active === current) return;
    current = active;
    for (const link of links) {
      const on = link.hash === `#${active.id}`;
      link.classList.toggle('active', on);
      if (on) link.setAttribute('aria-current', 'location');
      else link.removeAttribute('aria-current');
    }
    showActiveLink();
  }
  let queued = false;
  addEventListener('scroll', () => {
    if (!queued) {
      queued = true;
      requestAnimationFrame(() => { queued = false; update(); });
    }
  }, { passive: true });
  addEventListener('resize', update);
  update();
})();
