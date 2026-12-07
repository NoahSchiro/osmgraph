{ pkgs ? import <nixpkgs> {} }:

pkgs.mkShell {
  nativeBuildInputs = with pkgs; [
    pkg-config
	rustup
  ];

  buildInputs = with pkgs; [
    openssl
    fontconfig
    freetype
  ];
}
