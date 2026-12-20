const purlName = (name) => name.replace(/^@/, "%40");

function purl(d) {
  return `pkg:${d.ecosystem}/${purlName(d.name)}@${d.version}`;
}

function component(d) {
  return {
    type: "library",
    "bom-ref": purl(d),
    name: d.name,
    version: d.version,
    purl: purl(d),
    ...(d.license ? { licenses: [{ expression: d.license.replace(/\s*\/\s*/g, " OR ") }] } : {}),
  };
}

/** A CycloneDX 1.5 bill of materials: the components that ship in the app, without their graph. */
export function renderSbom(dependencies, appVersion, timestamp) {
  return JSON.stringify(
    {
      bomFormat: "CycloneDX",
      specVersion: "1.5",
      version: 1,
      metadata: {
        timestamp,
        component: { type: "application", name: "mfa-provider", version: appVersion, licenses: [{ license: { id: "AGPL-3.0-or-later" } }] },
      },
      components: dependencies.map(component),
    },
    null,
    2,
  );
}
