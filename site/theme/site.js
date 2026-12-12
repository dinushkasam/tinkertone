// The Lessons button opens and closes the Learn panel (design §12, Site) through mdBook's
// checkbox, whose change book.js handles: it shows or hides the panel, keeps its links out of
// the tab order while it's hidden, sets aria-expanded and remembers the choice. Where the
// panel covers the page, the page behind it is inert, so Tab stays in the bar and the panel,
// and Esc closes it and gives the focus back to the button.
(function learnPanelToggle() {
    const button = document.getElementById('mdbook-sidebar-toggle');
    const checkbox = document.getElementById('mdbook-sidebar-toggle-anchor');
    const covers = window.matchMedia('(max-width: 619px)');
    const page = document.getElementById('mdbook-page-wrapper');

    function cover() {
        page.inert = checkbox.checked && covers.matches;
    }
    checkbox.addEventListener('change', cover);
    covers.addEventListener('change', cover);

    function show(open) {
        checkbox.checked = open;
        checkbox.dispatchEvent(new Event('change'));
    }

    button.addEventListener('click', function() {
        show(!checkbox.checked);
    });
    document.addEventListener('keydown', function(e) {
        if (e.key === 'Escape' && checkbox.checked && covers.matches) {
            show(false);
            button.focus();
        }
    });
})();
