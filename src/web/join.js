// B82. Strip the fragment from the current history entry before the same-origin POST.
(() => {
  const token = location.hash.slice(1);
  history.replaceState(null, "", location.pathname);
  if (!/^[0-9a-f]{64}$/.test(token)) {
    document.getElementById("status").textContent = "받은 공유 링크를 전체 주소로 열어 주세요.";
    return;
  }
  const form = document.querySelector("form");
  form.elements.namedItem("token").value = token;
  form.submit();
})();
