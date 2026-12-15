@AccessControl.authorizationCheck: #CHECK
@EndUserText.label: 'Flight'
define root view entity ZI_Flight
  as select from sflight
  association [0..1] to ZI_Carrier as _Carrier on $projection.CarrierId = _Carrier.CarrierId
{
  key carrid   as CarrierId,
  key connid   as ConnectionId,
  key fldate   as FlightDate,
      price    as Price,
      currency as Currency
      seatsmax as SeatsMax,
      _Carrier
}
