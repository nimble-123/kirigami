@AccessControl.authorizationCheck: #CHECK
@EndUserText.label: 'Travel'
@ObjectModel: { usageType: { serviceQuality: #A, dataClass: #TRANSACTIONAL } }
define root view entity ZI_MDL_TRAVEL
  with parameters p_date : abap.dats
  as select from ztmdl_travel as t
    left outer join t000 on t000.mandt = t.client
  association [0..1] to I_Currency as _Currency on $projection.Currency = _Currency.Currency
{
  key t.carrier as Carrier,
      t.status  as Status,
      t.currency as Currency,
      _Currency
}
