'use strict';
// The app speaks English. t('{1} of {2}', 3, 5) puts the parts into a text; dates and numbers are written the way English is where this device is.
// The texts are written for a Mac. On another system t() puts its words into them, and leaves names such as “Mac Miller” alone.
window.lapWords = {
  locale: /^en\b/.test(navigator.language) ? undefined : 'en',
  /** 'mac', 'linux' or 'windows'. The app writes it in front of this file, or else it comes with the settings. */
  system: window.lapSystem ?? 'mac',
  /** What differs between the systems: keys, programs, or how something is allowed. */
  on: (mac, windows, linux = windows) => ({ mac, windows, linux })[lapWords.system],
  t(text, ...parts) {
    if (parts.length) text = text.replace(/\{(\d)\}/g, (_, n) => parts[n - 1]);
    if (lapWords.system === 'mac' || !text) return text;
    const win = lapWords.system === 'windows';
    return text.replace(/\b([Tt]he|[Yy]our|[Tt]his|[Aa]|whole|night,) Mac\b/g, '$1 computer').replace(/^Mac(?= (?:volume|switches|screen)$)/, 'Computer')
      .replace(/\bmacOS\b/g, win ? 'Windows' : 'Linux').replace(/\bin Finder\b/g, win ? 'in File Explorer' : 'among your files').replace(/Night Shift(?=$| is|,| and)/g, 'Night light').replace(/Mission Control/g, 'All windows')
      .replace(/⇧⌘(?=[A-Z])/g, 'Ctrl+Shift+').replace(/⌘(?=[A-Z])/g, 'Ctrl+');
  },
};
