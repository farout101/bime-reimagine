// Guide pages: highlight the section being read in "On this page", and keep
// that link visible inside the right column when the column scrolls.
(() => {
  const contents = document.querySelector('.story-contents');
  if (!contents) return;
  const links = [...contents.querySelectorAll('a[href^="#"]')];
  const sections = links.map((link) => document.getElementById(link.hash.slice(1))).filter(Boolean);
  if (!sections.length) return;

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
      if (on) {
        link.setAttribute('aria-current', 'location');
        const box = contents.getBoundingClientRect();
        const r = link.getBoundingClientRect();
        if (r.top < box.top || r.bottom > box.bottom) {
          contents.scrollTop += r.top - box.top - box.height / 2;
        }
      } else {
        link.removeAttribute('aria-current');
      }
    }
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
