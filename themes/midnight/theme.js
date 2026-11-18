// Midnight: a soft sheen that follows the pointer across the pager cards.
(function () {
  if (!window.matchMedia || !window.matchMedia("(hover: hover)").matches) return;
  document.addEventListener("pointermove", function (event) {
    var card = event.target.closest && event.target.closest(".pager a");
    if (!card) return;
    var box = card.getBoundingClientRect();
    card.style.setProperty("--mx", event.clientX - box.left + "px");
    card.style.setProperty("--my", event.clientY - box.top + "px");
  });
})();
