(() => {
  const header = document.querySelector('.site-header');
  if (!header) return;

  const menus = [...header.querySelectorAll('.nav-group')];
  const closeMenus = (except) => {
    for (const menu of menus) {
      if (menu !== except) menu.open = false;
    }
  };
  for (const menu of menus) {
    menu.addEventListener('toggle', () => {
      if (menu.open) closeMenus(menu);
    });
  }
  document.addEventListener('click', (event) => {
    if (!event.target.closest('.nav-group') || event.target.closest('.nav-menu a')) closeMenus();
  });
  document.addEventListener('keydown', (event) => {
    if (event.key !== 'Escape') return;
    const open = menus.find((menu) => menu.open);
    if (open) {
      closeMenus();
      open.querySelector('summary').focus();
    }
  });

  const narrow = matchMedia('(max-width: 999px)');
  const root = document.documentElement;
  const showHeader = () => header.classList.remove('site-header-hidden');
  let headerHeight = header.offsetHeight;
  function measure() {
    headerHeight = header.offsetHeight;
    root.style.setProperty('--header-h', `${headerHeight}px`);
  }
  measure();
  new ResizeObserver(measure).observe(header);

  const scrollPosition = () => Math.max(0, Math.min(scrollY, root.scrollHeight - innerHeight));
  let lastY = scrollPosition();
  let direction = 0;
  let travel = 0;
  let frame = 0;
  function update() {
    frame = 0;
    const y = scrollPosition();
    const delta = y - lastY;
    lastY = y;
    if (!narrow.matches) return;
    if (y <= 4) {
      travel = 0;
      showHeader();
      return;
    }
    if (!delta) return;
    const nextDirection = Math.sign(delta);
    if (direction !== nextDirection) travel = 0;
    direction = nextDirection;
    travel += Math.abs(delta);
    if (travel < 10) return;
    if (direction < 0) {
      showHeader();
    } else if (y >= headerHeight && !header.querySelector(':focus-visible')) {
      closeMenus();
      header.classList.add('site-header-hidden');
    }
  }
  addEventListener('scroll', () => {
    if (!frame) frame = requestAnimationFrame(update);
  }, { passive: true });
  narrow.addEventListener('change', () => {
    lastY = scrollPosition();
    travel = 0;
    showHeader();
  });
  header.addEventListener('focusin', showHeader);
})();
