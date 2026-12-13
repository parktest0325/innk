"""B43, B44. Locate the same editor and Hugo theme for rendering and packaging."""
from dataclasses import dataclass
from pathlib import Path


@dataclass(frozen=True)
class Checkouts:
    editor: Path
    hugo_theme: Path


def resolve(root, editor=None, hugo_theme=None):
    def find(requested, name, marker, option):
        if requested is not None:
            candidates = [requested]
        else:
            # Preserve the original ../inn/ layout and accept adjacent Git checkouts.
            candidates = [root.parent / "inn" / name, root.parent / name]
        for candidate in candidates:
            if (candidate / marker).is_file():
                return candidate.resolve()
        tried = ", ".join(str(path / marker) for path in candidates)
        raise ValueError(f"Cannot find {name}. Checked {tried}. Specify {option} PATH.")

    return Checkouts(
        find(editor, "im-not-notion", "src-tauri/Cargo.toml", "--editor"),
        find(hugo_theme, "im-not-notion-theme", "theme.toml", "--hugo-theme"),
    )


def parse_sites(parser, root):
    parser.add_argument("--editor", type=Path, help="im-not-notion checkout")
    parser.add_argument("--hugo-theme", type=Path, help="im-not-notion-theme checkout")
    args = parser.parse_args()
    try:
        return args, resolve(root, args.editor, args.hugo_theme)
    except ValueError as error:
        parser.error(str(error))
