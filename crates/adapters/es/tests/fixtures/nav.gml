<wfs:FeatureCollection xmlns:BU="http://inspire.ec.europa.eu/schemas/bu-core2d/4.0" xmlns:base="http://inspire.ec.europa.eu/schemas/base/3.3" xmlns:bu-base="http://inspire.ec.europa.eu/schemas/bu-base/4.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:xlink="http://www.w3.org/1999/xlink" numberMatched="1" numberReturned="1">
  <wfs:member>
    <BU:Building gml:id="ES.RRTN.BU.201010509A">
      <bu-base:conditionOfConstruction xlink:href="http://inspire.ec.europa.eu/codelist/ConditionOfConstructionValue/functional" xlink:title="functional" />
      <bu-base:inspireId>
        <base:Identifier>
          <base:localId>201010509A</base:localId>
          <base:namespace>ES.RRTN.BU</base:namespace>
        </base:Identifier>
      </bu-base:inspireId>
      <bu-base:currentUse>
        <bu-base:CurrentUse>
          <bu-base:currentUse xlink:href="http://inspire.ec.europa.eu/codelist/CurrentUseValue/collectiveResidence" xlink:title="collective residence" />
          <bu-base:percentage>100</bu-base:percentage>
        </bu-base:CurrentUse>
      </bu-base:currentUse>
      <BU:geometry2D>
        <bu-base:BuildingGeometry2D>
          <bu-base:geometry>
            <gml:MultiSurface gml:id="ES.RRTN.BU.201010509A.MS" srsName="http://www.opengis.net/def/crs/EPSG/0/25830">
              <gml:surfaceMember>
                <gml:Surface gml:id="ES.RRTN.BU.201010509A.MS.1">
                  <gml:patches>
                    <gml:PolygonPatch>
                      <gml:exterior>
                        <gml:LinearRing>
                          <gml:posList>610883.156 4741356.202 610882.775 4741357.456 610882.687 4741357.75 610882.163 4741359.473 610880.092 4741358.825 610878.771 4741362.74 610879.184 4741362.889 610879.792 4741363.109 610880.27 4741363.281 610881.654 4741363.78 610884.01 4741364.63 610887.94 4741366.047 610889.543 4741360.036 610889.819 4741358.563 610885.495 4741357.031 610883.156 4741356.202</gml:posList>
                        </gml:LinearRing>
                      </gml:exterior>
                    </gml:PolygonPatch>
                  </gml:patches>
                </gml:Surface>
              </gml:surfaceMember>
            </gml:MultiSurface>
          </bu-base:geometry>
          <bu-base:referenceGeometry>true</bu-base:referenceGeometry>
          <bu-base:horizontalGeometryReference xlink:href="http://inspire.ec.europa.eu/codelist/HorizontalGeometryReferenceValue/footPrint" xlink:title="foot print" />
          <bu-base:horizontalGeometryEstimatedAccuracy uom="m">0.1</bu-base:horizontalGeometryEstimatedAccuracy>
        </bu-base:BuildingGeometry2D>
      </BU:geometry2D>
    </BU:Building>
  </wfs:member>
</wfs:FeatureCollection>