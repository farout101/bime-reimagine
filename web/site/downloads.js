// Download links and copy buttons, for the home and install pages.
//
// Links marked data-download="<kind>" point at the latest release's file of
// that kind (they already point at the release page if GitHub's API is
// unavailable). Buttons marked data-copy="<id>" copy that element's text.

const repository = 'farout101/burmify';
const assetBase = 'https://github.com/' + repository + '/releases/download/';
const kinds = {
  'deb': name => (name.startsWith('burmify-ibus_') || name.startsWith('ibus-burmese-phonetic_')) && name.endsWith('.deb'),
  'rpm': name => (name.startsWith('burmify-ibus-') || name.startsWith('ibus-burmese-phonetic-')) && name.endsWith('.rpm'),
  'fcitx5-deb': name => (name.startsWith('burmify-fcitx5_') || name.startsWith('fcitx5-burmese-phonetic_')) && name.endsWith('.deb'),
  'fcitx5-rpm': name => (name.startsWith('burmify-fcitx5-') || name.startsWith('fcitx5-burmese-phonetic-')) && name.endsWith('.rpm'),
  'msi': name => name.endsWith('.msi'),
  'pkg': name => name.endsWith('.pkg'),
  'sums': name => name === 'SHA256SUMS',
};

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
  for (const [kind, matches] of Object.entries(kinds)) {
    const asset = assets.find(a => a.name.startsWith('burmify-') && matches(a.name))
      ?? assets.find(a => matches(a.name));
    for (const link of document.querySelectorAll(`[data-download="${kind}"]`)) {
      if (kind === 'pkg' && link.dataset.optional !== undefined) link.hidden = !asset;
      if (!asset) continue;
      link.href = asset.browser_download_url;
      if (link.dataset.label !== undefined) link.textContent = link.dataset.label.replace('{name}', asset.name);
    }
  }
  for (const el of document.querySelectorAll('[data-release-tag]')) {
    el.textContent = el.dataset.releaseTag.replace('{tag}', release.tag_name);
  }
}

showRelease().catch(() => {});

for (const button of document.querySelectorAll('[data-copy]')) {
  button.addEventListener('click', async () => {
    const source = document.getElementById(button.dataset.copy);
    if (!source) return;
    try {
      await navigator.clipboard.writeText(source.innerText.trim());
      button.textContent = 'Copied';
    } catch {
      button.textContent = 'Select and copy';
    }
    setTimeout(() => { button.textContent = 'Copy'; }, 2000);
  });
}
