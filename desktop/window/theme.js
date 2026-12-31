'use strict';
// Dark, light, or like the Mac. It is about this window only, so it needs no Save. In the head, so that nothing flashes.
{
  const mac = matchMedia('(prefers-color-scheme: light)'); let theme = 'dark'; try { theme = localStorage.getItem('theme') ?? theme; } catch { /* then it is dark each time */ }
  const wear = () => { document.documentElement.classList.toggle('light', theme === 'light' || (theme === 'mac' && mac.matches)); window.ipc?.postMessage(JSON.stringify({ do: 'theme', value: theme })); };
  mac.onchange = () => theme === 'mac' && wear(); wear();
  addEventListener('DOMContentLoaded', () => { const pick = document.getElementById('theme'); pick.value = theme; pick.onchange = () => { theme = pick.value; try { localStorage.setItem('theme', theme); } catch { /* until it closes */ } wear(); }; });
}
