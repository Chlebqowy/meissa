# The input tarball contains the staged package's usr/ tree.
# Pass --define 'app_version X.Y.Z' to rpmbuild. package_suffix is optional.
%global debug_package %{nil}

Name:           meissa
Version:        %{app_version}
Release:        1%{?package_suffix}
Summary:        Terminal workspace for coding agents
License:        MIT
URL:            https://github.com/Chlebqowy/meissa
Source0:        %{name}-%{version}-%{_arch}.tar.gz
ExclusiveArch:  x86_64 aarch64
BuildRequires:  desktop-file-utils

%description
A terminal workspace for Antigravity, Claude Code, Codex, Kimi and local LLM agents, powered by
the Acrux engine.

%install
mkdir -p "%{buildroot}"
tar -xzf "%{SOURCE0}" -C "%{buildroot}"

%check
desktop-file-validate "%{buildroot}%{_datadir}/applications/meissa.desktop"

%files
%license %{_datadir}/doc/meissa/LICENSE
%doc %{_datadir}/doc/meissa/THIRD_PARTY_NOTICES.txt
%{_bindir}/meissa
%{_datadir}/applications/meissa.desktop
%{_datadir}/icons/hicolor/256x256/apps/meissa.png
