export type WizardStep = 1 | 2 | 3 | 4;

export const WIZARD_STEPS: Array<{ id: WizardStep; title: string; subtitle: string }> = [
  { id: 1, title: "Create App", subtitle: "Register on GitHub" },
  { id: 2, title: "Credentials", subtitle: "ID, slug & .pem key" },
  { id: 3, title: "Install", subtitle: "Authorize repositories" },
  { id: 4, title: "Connect", subtitle: "Select active account" },
];
