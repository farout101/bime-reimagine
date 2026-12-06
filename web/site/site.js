const canvas = document.querySelector('#skyline');
const ctx = canvas.getContext('2d');
const themeToggle = document.querySelector('#theme-toggle');
const isLight = () => document.documentElement.dataset.theme === 'light';

function updateThemeLabel() {
  themeToggle.setAttribute('aria-label', isLight() ? 'Switch to dark mode' : 'Switch to light mode');
}

themeToggle.addEventListener('click', () => window.toggleBimeTheme());
window.addEventListener('bime-theme-change', updateThemeLabel);
updateThemeLabel();

if (ctx) {
  const motion = matchMedia('(prefers-reduced-motion: reduce)');
  const stars = [
    [12, 33], [23, 19], [43, 38], [56, 23], [78, 13], [102, 30], [127, 39], [144, 13],
    [150, 53], [176, 26], [204, 16], [229, 29], [252, 15], [282, 33], [304, 17], [298, 72],
    [14, 55], [105, 14], [122, 20], [161, 33], [191, 55], [224, 63], [244, 54], [311, 49],
  ];
  const canopy = [
    [33, 79, 39, 29], [63, 71, 46, 35], [86, 78, 42, 31], [26, 64, 41, 30],
    [56, 58, 44, 33], [88, 61, 41, 28], [43, 48, 39, 27], [72, 47, 36, 30],
    [65, 40, 34, 28],
  ];
  const leaves = [[19, 74], [34, 60], [47, 52], [57, 70], [64, 46], [74, 52],
    [81, 67], [93, 68], [105, 77], [97, 89], [37, 88], [71, 81]];
  const pagodaCourses = [[2, 7], [8, 2], [4, 7], [8, 3], [6, 7], [12, 3], [9, 5],
    [15, 4], [13, 4], [18, 4], [22, 5], [28, 6], [35, 7], [43, 8], [51, 7],
    [58, 4], [63, 5], [71, 5], [81, 5]];
  const pagodaCenter = 205;
  const shore = 137;
  const lakeLetters = [
    ['က', 'ka gyi', 38, 170],
    ['ခ', 'kha khway', 99, 176],
    ['ဂ', 'ga ngal', 160, 171],
    ['ဃ', 'ga gyi', 220, 176],
    ['င', 'nga', 280, 171],
  ];
  const walkers = [[116, 149, .7, 0], [265, 286, 3.2, 1], [291, 314, 5.7, 2]];

  function verticalGradient(top, bottom, stops) {
    const gradient = ctx.createLinearGradient(0, top, 0, bottom);
    for (const [offset, color] of stops) gradient.addColorStop(offset, color);
    return gradient;
  }

  const dark = {
    sky: verticalGradient(0, shore, [[0, '#101936'], [.5, '#1c2b53'], [.82, '#3f4b78'], [1, '#605776']]),
    lake: verticalGradient(shore, canvas.height, [[0, '#2a4770'], [.48, '#182d51'], [1, '#0b172e']]),
    clouds: ['#344574', '#4a5a87'], hills: ['#2d406a', '#223458'],
    trunk: ['#574545', '#926a47', '#674947', '#b58b5c'],
    leaves: ['#183c50', '#23586a', '#2c6270', '#294958', '#43818a', '#70a6a8', '#477e87'],
    ground: ['#284356', '#45646a', '#618487'], shore: '#5b7599',
    waves: ['#7098bf', '#45648b', '#36587c'],
    reflection: ['#a68158', '#5d7191', '#f0c98d', '#9c7865'],
    pagoda: ['#ffdc77', '#e4aa46', '#a66a34', '#ffdc7e', '#ffe59b', '#99683f', '#d5a358'],
    letters: { glyph: '#ffe08a', label: '#e5eeff', outline: '#0d1931' },
    people: { skin: '#f3c794', clothes: ['#e8a765', '#77b8c8', '#c992b6'], legs: '#151b34' },
  };
  const light = {
    sky: verticalGradient(0, shore, [[0, '#80bddc'], [.44, '#b8dfed'], [.77, '#ecedf0'], [1, '#fff0ca']]),
    lake: verticalGradient(shore, canvas.height, [[0, '#97c5cf'], [.48, '#7cb2ca'], [1, '#517fa3']]),
    clouds: ['#d4e8ee', '#f5f7f1'], hills: ['#91a9b0', '#72989f'],
    trunk: ['#7f5947', '#b48755', '#8e6548', '#d8a96c'],
    leaves: ['#336354', '#3f8062', '#549775', '#56877a', '#78ac83', '#b2cfa0', '#7aaf89'],
    ground: ['#597a66', '#779681', '#a2b696'], shore: '#dceadd',
    waves: ['#deedf0', '#9bc7d7', '#6e9eac'],
    reflection: ['#b49364', '#7297a8', '#fff2b8', '#b8a178'],
    pagoda: ['#ffefb1', '#eab354', '#b57b39', '#ffde83', '#fff0b8', '#9e784c', '#d5a860'],
    letters: { glyph: '#fff0a9', label: '#112c49', outline: '#f3f5e3' },
    people: { skin: '#a8603a', clothes: ['#824353', '#2c687d', '#77538c'], legs: '#203b50' },
  };

  const moonGlow = ctx.createRadialGradient(274, 55, 7, 274, 55, 42);
  moonGlow.addColorStop(0, '#f8dfa348');
  moonGlow.addColorStop(1, '#f8dfa300');
  const sunGlow = ctx.createRadialGradient(274, 55, 11, 274, 55, 47);
  sunGlow.addColorStop(0, '#ffed9fcc');
  sunGlow.addColorStop(1, '#ffed9f00');


  function rect(x, y, width, height, color) {
    ctx.fillStyle = color;
    ctx.fillRect(x, y, width, height);
  }

  function drawStars(time) {
    for (const [index, [x, y]] of stars.entries()) {
      const glow = Math.sin(time * (1.15 + index % 4 * .34) + index * 2.4);
      const color = index % 3 ? '#b2d4ef' : '#ffe08b';
      rect(x, y, glow > .25 ? 2 : 1, glow > .25 ? 2 : 1, glow > -.35 ? color : '#617cab');
      if (glow > .8) {
        rect(x - 2, y, 6, 1, color);
        rect(x, y - 2, 1, 6, color);
      }
    }
  }

  function drawCelestial(daytime, time) {
    rect(226, 7, 94, 94, daytime ? sunGlow : moonGlow);
    if (daytime) {
      rect(265, 37, 18, 36, '#f8c553');
      rect(260, 42, 28, 26, '#ffe18b');
      rect(256, 47, 36, 16, '#ffe18b');
      rect(265, 44, 13, 16, '#fff1b6');
      for (let ray = 0; ray < 8; ray++) {
        const angle = ray * Math.PI / 4;
        const radius = 24 + Math.round(Math.sin(time * 1.3 + ray) * 2);
        const x = Math.round(274 + Math.cos(angle) * radius);
        const y = Math.round(55 + Math.sin(angle) * radius);
        rect(x - 1, y - 1, 3, 3, '#fff0a1');
      }
      return;
    }

    // Keep the crescent's opening transparent so the gradient remains visible.
    for (let y = -18; y <= 19; y += 2) {
      const outer = Math.floor(Math.sqrt(20 * 20 - y * y));
      const innerY = y + 7;
      const inner = Math.sqrt(Math.max(0, 20 * 20 - innerY * innerY));
      const right = inner > 0 ? Math.min(outer, Math.floor(10 - inner)) : outer;
      if (right > -outer) rect(274 - outer, 55 + y, right + outer, 2, y < 10 ? '#f5d784' : '#ffebaa');
    }
  }

  function drawSky(time, palette, daytime) {
    rect(0, 0, canvas.width, canvas.height, palette.sky);
    if (!daytime) drawStars(time);
    for (const [x, y, width] of [[2, 43, 41], [115, 68, 42], [235, 77, 73]]) {
      rect(x, y + 4, width, 2, palette.clouds[0]);
      rect(x + 9, y + 2, width - 18, 2, palette.clouds[0]);
      rect(x + 16, y, width - 32, 2, palette.clouds[1]);
    }

    for (const [x, y, width] of [[0, 102, 63], [42, 94, 76], [105, 109, 72], [160, 100, 75], [221, 91, 75], [272, 103, 48]]) {
      rect(x, y + 9, width, shore - y - 9, palette.hills[0]);
      rect(x + 5, y + 5, width - 14, 4, palette.hills[0]);
      rect(x + 12, y, width - 28, 5, palette.hills[0]);
    }
    for (const [x, y, width] of [[0, 123, 69], [66, 119, 58], [118, 126, 47], [238, 122, 50], [278, 118, 42]]) {
      rect(x, y + 4, width, shore - y - 4, palette.hills[1]);
      rect(x + 8, y, width - 16, 4, palette.hills[1]);
    }
  }

  function drawTree(time, { trunk, leaves: leafColors, ground }) {
    rect(56, 113, 18, 21, trunk[0]);
    rect(59, 90, 11, 43, trunk[1]);
    rect(63, 91, 9, 43, trunk[2]);
    rect(62, 114, 2, 15, trunk[3]);
    rect(47, 102, 17, 5, trunk[2]);
    rect(67, 94, 21, 5, trunk[2]);
    rect(50, 130, 29, 5, trunk[2]);

    for (const [index, [x, y, width, height]] of canopy.entries()) {
      const sway = Math.round(Math.sin(time * 1.4 + index * .6));
      const left = x - Math.floor(width / 2) + sway;
      const color = index < 3 ? leafColors[0] : (index % 2 ? leafColors[1] : leafColors[2]);
      rect(left, y + 8, width, height - 16, color);
      rect(left + 5, y + 3, width - 10, height - 6, color);
      rect(left + 11, y, width - 22, height, color);
      rect(left + 10, y + 3, width - 22, 2, index < 3 ? leafColors[3] : leafColors[4]);
    }

    for (const [index, [x, y]] of leaves.entries()) {
      const breeze = Math.sin(time * 1.6 + index * 1.2);
      rect(x + Math.round(breeze), y, 4, 1, breeze > .45 ? leafColors[5] : leafColors[6]);
    }
    rect(7, 134, 114, 3, ground[0]);
    rect(14, 132, 90, 2, ground[1]);
    rect(26, 131, 17, 1, ground[2]);
    rect(87, 130, 11, 2, ground[1]);
  }

  function drawPagoda(colors) {
    let y = 132 - pagodaCourses.reduce((height, [, courseHeight]) => height + courseHeight, 0);
    for (const [index, [width, height]] of pagodaCourses.entries()) {
      const left = pagodaCenter - Math.floor(width / 2);
      rect(left, y, width, height, index % 4 === 0 ? colors[0] : colors[1]);
      if (width > 8) {
        const shadow = Math.floor(width * .28);
        rect(left + width - shadow, y, shadow, height, colors[2]);
        rect(left + Math.floor(width * .16), y, Math.max(1, Math.floor(width * .18)), height, colors[3]);
      }
      if (width >= 51) rect(left + 2, y, Math.floor(width * .6), 1, colors[4]);
      y += height;
    }
    rect(157, 132, 97, 3, colors[5]);
    rect(149, 135, 113, 2, colors[6]);
  }

  function drawLake(time, palette) {
    rect(0, shore, canvas.width, canvas.height - shore, palette.lake);
    rect(0, shore, canvas.width, 1, palette.shore);

    for (let index = 0; index < 11; index++) {
      const y = shore + 3 + index * 5;
      const width = 60 - index * 5;
      const shift = Math.round(Math.sin(time * 1.8 + index * .67) * (2 + index / 2));
      const x = pagodaCenter - Math.floor(width / 2) + shift;
      rect(x, y, width, 1, index < 5 ? palette.reflection[0] : palette.reflection[1]);
      rect(x + Math.floor(width * .32), y + 1, Math.floor(width * .42), 1, index < 4 ? palette.reflection[2] : palette.reflection[3]);
    }

    for (let index = 0; index < 36; index++) {
      const y = shore + 2 + index * 7 % 57;
      const x = (index * 47 + 9) % 307 + Math.round(Math.sin(time * 1.4 + index) * 4);
      if (x > 170 && x < 240) continue;
      const width = 5 + index % 12;
      rect(x, y, width, 1, index % 4 === 0 ? palette.waves[0] : palette.waves[1]);
    }
    for (let index = 0; index < 7; index++) {
      const shift = Math.round(Math.sin(time * 1.4 + index * .9) * 3);
      const width = 37 - index * 4;
      rect(65 - Math.floor(width / 2) + shift, shore + 5 + index * 5, width, 1, palette.waves[2]);
    }
  }

  function drawWalkers(time, { skin, clothes, legs }) {
    for (const [left, right, start, outfit] of walkers) {
      const distance = right - left;
      const travel = (time * 5 + start * 8) % (distance * 2);
      const direction = travel < distance ? 1 : -1;
      const x = Math.round(left + (direction === 1 ? travel : 2 * distance - travel));
      const stride = Math.floor(time * 8 + outfit) % 2;
      rect(x - 1, 127 + stride, 3, 2, skin);
      rect(x - 2, 129 + stride, 5, 3, clothes[outfit]);
      rect(x + 2 * direction, 130 + stride, 2, 1, clothes[outfit]);
      rect(x - 2 + stride, 133, 2, 2, legs);
      rect(x + 1 - stride, 133, 2, 2, legs);
    }
  }

  function drawLakeLetters(time, palette) {
    const { glyph, label, outline } = palette.letters;
    ctx.save();
    ctx.textAlign = 'center';
    ctx.textBaseline = 'alphabetic';
    ctx.lineJoin = 'round';
    for (const [index, [letter, name, center, waterline]] of lakeLetters.entries()) {
      const phase = time * .9 + index * 1.1;
      const x = Math.round(center + Math.sin(phase) * 9);
      const y = Math.round(waterline + Math.sin(time * 2 + index) * 2);
      const wake = Math.cos(phase) > 0 ? -1 : 1;
      rect(x - 9, y + 2, 18, 1, palette.waves[0]);
      rect(x + 15 * wake - 5, y + 4, 10, 1, palette.waves[1]);
      rect(x + 21 * wake - 3, y + 6, 6, 1, palette.waves[0]);

      ctx.font = '700 22px Padauk, "Noto Sans Myanmar", "Myanmar Text", sans-serif';
      ctx.lineWidth = 2;
      ctx.strokeStyle = dark.letters.outline;
      ctx.strokeText(letter, x, y + 1);
      ctx.fillStyle = glyph;
      ctx.fillText(letter, x, y + 1);
      ctx.font = '700 9px "Pixelify Sans", monospace';
      ctx.lineWidth = 1.5;
      ctx.strokeStyle = outline;
      ctx.strokeText(name, x, y + 13);
      ctx.fillStyle = label;
      ctx.fillText(name, x, y + 13);
    }
    ctx.restore();
  }

  function drawScene(time, daytime) {
    const palette = daytime ? light : dark;
    drawSky(time, palette, daytime);
    drawTree(time, palette);
    drawPagoda(palette.pagoda);
    drawWalkers(time, palette.people);
    drawLake(time, palette);
    drawLakeLetters(time, palette);
  }

  let frame = 0;
  let lastStep = -1;
  let transitionStart = null;
  let themePosition = Number(isLight());
  let startPosition = themePosition;
  let destination = themePosition;
  const transitionLength = 620;
  const nightScene = document.createElement('canvas');
  nightScene.width = canvas.width;
  nightScene.height = canvas.height;
  const night = nightScene.getContext('2d');

  function drawFrame(time) {
    if (themePosition > 0 && themePosition < 1) {
      drawScene(time, false);
      night.drawImage(canvas, 0, 0);
      drawScene(time, true);
      ctx.save();
      ctx.globalAlpha = 1 - themePosition;
      ctx.drawImage(nightScene, 0, 0);
      ctx.restore();
    } else {
      drawScene(time, themePosition === 1);
    }

    ctx.save();
    ctx.beginPath();
    ctx.rect(0, 0, canvas.width, 93);
    ctx.clip();
    for (const [daytime, elevation] of [[false, 1 - themePosition], [true, themePosition]]) {
      if (elevation === 0) continue;
      const descent = 1 - elevation;
      ctx.save();
      ctx.globalAlpha = Math.min(1, elevation * 2);
      ctx.translate((daytime ? -16 : 16) * descent, 105 * descent);
      drawCelestial(daytime, time);
      ctx.restore();
    }
    ctx.restore();
  }

  function animate(now) {
    const step = Math.floor(now / 84);
    const transitioning = transitionStart !== null;
    if (transitioning) {
      const progress = Math.min(1, Math.max(0, (now - transitionStart) / transitionLength));
      const eased = progress * progress * (3 - 2 * progress);
      themePosition = startPosition + (destination - startPosition) * eased;
      if (progress === 1) transitionStart = null;
    }
    if (step !== lastStep || transitioning) {
      drawFrame(step * .084);
      lastStep = step;
    }
    frame = requestAnimationFrame(animate);
  }

  function updateMotion() {
    cancelAnimationFrame(frame);
    lastStep = -1;
    if (motion.matches) {
      transitionStart = null;
      themePosition = Number(isLight());
      drawFrame(0);
      return;
    }
    if (transitionStart === null) drawFrame(0);
    frame = requestAnimationFrame(animate);
  }

  motion.addEventListener('change', updateMotion);
  window.addEventListener('bime-theme-change', () => {
    destination = Number(isLight());
    if (motion.matches || !night) {
      transitionStart = null;
      themePosition = destination;
      drawFrame(0);
      return;
    }
    startPosition = themePosition;
    transitionStart = performance.now();
  });
  updateMotion();
  Promise.allSettled([
    document.fonts.load('700 22px Padauk', 'ကခဂဃင'),
    document.fonts.load('700 9px "Pixelify Sans"'),
  ]).then(() => {
    if (motion.matches) drawFrame(0);
  });
}

const repository = 'farout101/bime-reimagine';
const assetBase = 'https://github.com/' + repository + '/releases/download/';
const types = ['deb', 'rpm', 'msi', 'pkg'];

async function showRelease() {
  const response = await fetch('https://api.github.com/repos/' + repository + '/releases/latest', {
    signal: AbortSignal.timeout(6000)
  });
  if (!response.ok) return;
  const release = await response.json();
  if (typeof release.tag_name !== 'string' || !Array.isArray(release.assets)) return;

  const assets = release.assets.filter(asset =>
    typeof asset.name === 'string' &&
    typeof asset.browser_download_url === 'string' &&
    asset.browser_download_url.startsWith(assetBase)
  );
  for (const type of types) {
    const asset = assets.find(item => item.name.endsWith('.' + type));
    const link = document.getElementById(type);
    if (type === 'pkg') {
      link.hidden = !asset;
      document.getElementById('mac-status').hidden = Boolean(asset);
    }
    if (!asset) continue;
    link.href = asset.browser_download_url;
    link.textContent = 'Download .' + type;
  }

  const checksum = assets.find(asset => asset.name === 'SHA256SUMS');
  if (checksum) document.getElementById('checksums').href = checksum.browser_download_url;
  document.getElementById('release-link').textContent = 'Latest release · ' + release.tag_name;
}

showRelease().catch(() => {
  // The links already point to the latest release if the GitHub API is unavailable.
});

const demo = document.querySelector('.demo');
const practiceChoices = document.querySelectorAll('.practice-choice');
for (const choice of practiceChoices) {
  choice.addEventListener('click', () => {
    for (const option of practiceChoices) option.setAttribute('aria-pressed', String(option === choice));
    document.getElementById('practice-input').textContent = choice.querySelector('code').textContent;
    document.getElementById('practice-output').textContent = choice.querySelector('.burmese').textContent;
    document.getElementById('try').scrollIntoView({ block: 'start' });
    demo.contentDocument?.getElementById('ed')?.focus({ preventScroll: true });
  });
}

function openInstallSteps(hash) {
  if (!hash.startsWith('#install-')) return;
  const details = document.getElementById(hash.slice(1));
  if (details) details.open = true;
}

for (const link of document.querySelectorAll('.setup-link')) {
  link.addEventListener('click', () => openInstallSteps(link.hash));
}
window.addEventListener('hashchange', () => openInstallSteps(location.hash));
openInstallSteps(location.hash);
