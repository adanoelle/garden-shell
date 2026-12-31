# modules/aspects/terminal.nix — terminal stack (kitty, fish, kakoune)
{ garden, self, ... }:
{
  garden.terminal = {
    # toolkit provides the garden-themes binary that all the sourced theme
    # files below depend on; without it a consumer of garden.terminal gets
    # include directives pointing at files nothing can generate.
    includes = [ garden.palette garden.toolkit ];

    nixos = { pkgs, ... }: {
      # S1 stub: system-level terminal config
    };

    homeManager = { config, pkgs, ... }:
      let
        themesDir = "${config.xdg.configHome}/garden/themes";
        gardenThemes = self.packages.${pkgs.stdenv.hostPlatform.system}.garden-themes;
      in
      {
        # Seed ~/.config/garden/themes/ on first activation so a fresh
        # machine gets a themed terminal without a manual `garden-themes
        # apply`. Guarded on the manifest so an existing installation's
        # runtime palette selection is never clobbered. Also runs when a
        # generator added since the last apply (helix, ghostty, gtk, niri) has no
        # output yet; apply regenerates for the palette that is active in
        # the mutable palettes.toml, so the selection is kept. Runs after
        # gardenPalettes (palette.nix) so palettes.toml exists. Best-effort:
        # a seed failure must not abort the whole activation.
        home.activation.gardenThemesSeed =
          config.lib.dag.entryAfter [ "writeBoundary" "gardenPalettes" ] ''
            if [ ! -f "${themesDir}/.manifest.json" ] \
              || [ ! -f "${themesDir}/helix/garden.toml" ] \
              || [ ! -f "${themesDir}/ghostty/garden-theme" ] \
              || [ ! -f "${themesDir}/gtk/garden-colors.css" ] \
              || [ ! -f "${themesDir}/niri/garden.kdl" ]; then
              ${gardenThemes}/bin/garden-themes apply \
                || echo "warning: garden-themes seed failed; run 'garden-themes apply' manually" >&2
            fi
          '';
        # Kitty: include garden theme from mutable themes dir so SIGUSR1
        # config reload picks up palette changes across all instances.
        # Relative path from ~/.config/kitty/ to ~/.config/garden/themes/.
        # The garden mono face (Settings → palette → typography) is written
        # by the shell to ~/.config/garden/fonts/kitty.conf; globinclude
        # tolerates the file not existing yet (shell never started), and as
        # the last font_family it overrides the consumer's default.
        programs.kitty.extraConfig = ''
          include ../garden/themes/kitty/garden-theme.conf
          globinclude ../garden/fonts/kitty.conf
        '';

        # Fish: source garden themes and symlink tool-specific theme files
        # on shell init. Universal variables propagate to all sessions, but
        # this ensures new sessions start with the current palette.
        programs.fish.interactiveShellInit = ''
          # Fish syntax colors
          if test -f ${themesDir}/fish/garden-theme.fish
            source ${themesDir}/fish/garden-theme.fish
          end

          # fzf colors
          if test -f ${themesDir}/fzf/garden-theme.fish
            source ${themesDir}/fzf/garden-theme.fish
          end

          # bat: symlink tmTheme and rebuild cache when theme changes.
          # Compare mtime so a palette switch triggers a cache rebuild.
          if test -f ${themesDir}/bat/garden.tmTheme
            mkdir -p ~/.config/bat/themes
            ln -sf ${themesDir}/bat/garden.tmTheme ~/.config/bat/themes/garden.tmTheme
            if not test -f ~/.cache/bat/themes.bin
              or test ${themesDir}/bat/garden.tmTheme -nt ~/.cache/bat/themes.bin
              bat cache --build 2>/dev/null
            end
          end

          # btop: symlink theme into btop's discovery directory
          if test -f ${themesDir}/btop/garden.theme
            mkdir -p ~/.config/btop/themes
            ln -sf ${themesDir}/btop/garden.theme ~/.config/btop/themes/garden.theme
          end

          # yazi: symlink as yazi's theme.toml (merged over preset)
          if test -f ${themesDir}/yazi/garden-theme.toml
            ln -sf ${themesDir}/yazi/garden-theme.toml ${config.xdg.configHome}/yazi/theme.toml
          end

        '';

        # Kakoune: source garden theme on editor startup.
        programs.kakoune.extraConfig = ''
          try %{ source ${themesDir}/kak/garden.kak }
        '';

        # bat: use garden tmTheme for syntax highlighting.
        home.sessionVariables.BAT_THEME = "garden";

        # lazygit: merge garden theme overlay with base lazygit config.
        # LG_CONFIG_FILE accepts a comma-separated list; the second
        # file's values override the first.
        home.sessionVariables.LG_CONFIG_FILE =
          "${config.xdg.configHome}/lazygit/config.yml,${themesDir}/lazygit/garden.yml";

        # zathura: include garden theme from the themes directory.
        programs.zathura.extraConfig = ''
          include ${themesDir}/zathura/gardenrc
        '';
      };
  };
}
