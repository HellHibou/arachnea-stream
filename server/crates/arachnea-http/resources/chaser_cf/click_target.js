(() => {{
  if (document.readyState !== 'complete') return false;
  const element = document.querySelector({selector});
  if (!element) return false;
  element.click();
  return true;
}})()
