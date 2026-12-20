const purlName = (name) => name.replace(/^@/, "%40");

function purl(d) {
  return `pkg:${d.ecosystem}/${purlName(d.name)}@${d.version}`;
}

const SPDX_EXPRESSION = /^[A-Za-z0-9.+-]+(?:[\s()]+[A-Za-z0-9.+-]+)*[\s()]*$/;

/** An SPDX expression where it is one, the text as a name where it is not ("SEE LICENSE IN ..."). */
function licence(text) {
  const expression = text.replace(/\s*\/\s*/g, " OR ");
  const isExpression = SPDX_EXPRESSION.test(expression) && !/^(SEE|UNLICENSED)/i.test(expression);
  return isExpression ? { expression } : { license: { name: text } };
}

function component(d) {
  return {
    type: "library",
    "bom-ref": purl(d),
    name: d.name,
    version: d.version,
    purl: purl(d),
    ...(d.license ? { licenses: [licence(d.license)] } : {}),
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
