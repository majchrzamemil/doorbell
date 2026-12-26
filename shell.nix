{ pkgs ? import <nixpkgs> {} }:
pkgs.mkShell {
  packages = with pkgs; [
    cargo
    rustc
    gcc
    pkg-config
    alsa-lib
  ];
}
