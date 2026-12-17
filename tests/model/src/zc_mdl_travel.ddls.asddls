@AccessControl.authorizationCheck: #NOT_REQUIRED
define root view entity ZC_MDL_TRAVEL
  as projection on ZI_MDL_TRAVEL
{
  key Carrier,
      Status
}
